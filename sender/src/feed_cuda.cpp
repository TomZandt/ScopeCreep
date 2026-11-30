// The CUDA half of the Sender's frame transport (Linux and Windows); see feed_core.h for the shared half. Rules for
// this file (ADR 0003, Resolve never waits):
//  - no cudaStreamSynchronize / cudaEventSynchronize / cudaDeviceSynchronize, anywhere;
//  - the completion callback (a CUDA thread) only publishes the slot, which touches only atomics;
//  - everything that takes real time (cudaMalloc, pinning the Feed's memory, creating the stream) runs on the
//    worker thread through Backend::reserve and Backend::attach, never on a render thread.
#include "feed_core.h"

#include "platform.h"
#include "scopecreep_feed.h"
#include "sender_log.h"

#include <atomic>
#include <condition_variable>
#include <cstdlib>
#include <deque>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#include <cuda_runtime.h>

namespace scopecreep {
namespace {

// Resolve may render on any of the machine's GPUs, or on several at once (Resolve's multi-GPU setting), and a CUDA
// stream, event or buffer belongs to exactly one of them: mixing them is "invalid resource handle". So the Sender
// keeps one set of them per GPU (DeviceRes), made on the GPU a frame is actually on, which it reads from the frame's
// own pointer. The Feed's host memory is shared by all of them (pinned as portable).
constexpr int kMaxDevices = 64;
constexpr uint64_t kDeviceRetryNs = 5ull * 1000000000ull;  // after a GPU's staging could not be made, leave it alone for a while

// The GPU the first frame was on: the one the first ring is made for. -1 until a frame has been seen.
std::atomic<int> gFirstDevice{-1};

// The GPU that owns a frame in graphics memory, or -1 if the runtime cannot say.
int deviceOf(const void* p)
{
    cudaPointerAttributes a{};
    if (cudaPointerGetAttributes(&a, p) != cudaSuccess) { cudaGetLastError(); return -1; }
    return a.type == cudaMemoryTypeDevice || a.type == cudaMemoryTypeManaged ? a.device : -1;
}

int stagingCount()
{
    const std::string v = envValue("SCOPECREEP_SENDER_STAGING");
    const int n = !v.empty() ? std::atoi(v.c_str()) : 2;  // Stage 0 ran with two; graphics memory is tight, so no more
    return n < 1 ? 1 : (n > 4 ? 4 : n);
}

// "GPU 1 (NVIDIA RTX A5000, 24 GB, compute 8.6) of 2" for the log: which card a line is about, and how many there are.
std::string describeDevice(int device)
{
    cudaDeviceProp p{};
    int count = 0;
    cudaGetDeviceCount(&count);
    if (cudaGetDeviceProperties(&p, device) != cudaSuccess) { cudaGetLastError(); return "GPU " + std::to_string(device); }
    return "GPU " + std::to_string(device) + " of " + std::to_string(count) + " (" + p.name + ", " + std::to_string(p.totalGlobalMem / 1000000000ull) +
           " GB, compute " + std::to_string(p.major) + "." + std::to_string(p.minor) + ")";
}

std::string cudaError(const char* what, cudaError_t e) { return std::string(what) + ": " + cudaGetErrorString(e); }

// Test hook: a staging buffer bigger than SCOPECREEP_SENDER_GPU_LIMIT_MB fails as if the GPU were full, so running
// short can be checked without filling the GPU Resolve is using. Read on the worker thread only.
bool overGpuLimit(size_t bytes)
{
    const std::string v = envValue("SCOPECREEP_SENDER_GPU_LIMIT_MB");
    return !v.empty() && bytes > (size_t)std::strtoull(v.c_str(), nullptr, 10) * 1000000ull;
}

// What the app shows (after "Sender: ") when a staging buffer of `bytes` could not be had.
std::string outOfGpuMemory(size_t bytes)
{
    return "Not enough GPU memory in Resolve to send frames (needs about " + std::to_string((bytes + 999999) / 1000000) +
           " MB). Close another GPU app; the Sender tries again every few seconds.";
}

// Runs on a CUDA thread when the copy into a slot has finished: publish the frame.
void CUDART_CB onCopied(void* arg) { feedSlotDone((SlotRef*)arg); }

// One GPU's share of a ring.
struct DeviceRes {
    int device = 0;
    cudaStream_t stream = nullptr;         // the Sender's own stream: the copies to host memory run here, not on Resolve's
    cudaEvent_t staged = nullptr;          // "the frame is in staging", recorded on Resolve's stream
    std::vector<void*> staging;            // device buffers, each slot_capacity bytes
    std::vector<cudaEvent_t> stagingFree;  // complete when the copy out of that staging buffer has finished
    int nextStaging = 0;
    ~DeviceRes()
    {
        cudaSetDevice(device);
        for (void* p : staging) cudaFree(p);
        for (cudaEvent_t e : stagingFree) cudaEventDestroy(e);
        if (staged) cudaEventDestroy(staged);
        if (stream) cudaStreamDestroy(stream);
    }
};

// What a ring's helper requests share with the ring, so a request for a ring that has been freed is harmless.
struct RingState {
    size_t capacity = 0;
    std::mutex mu;  // held while a DeviceRes is being made or the ring is being freed
    bool dead = false;
    std::unique_ptr<DeviceRes> owned[kMaxDevices];
    std::atomic<DeviceRes*> res[kMaxDevices];          // set once complete; read by render threads
    std::atomic<bool> requested[kMaxDevices];          // someone has asked for it (cleared to allow a retry)
    std::atomic<uint64_t> retryAfterNs[kMaxDevices];
    RingState()
    {
        for (int i = 0; i < kMaxDevices; ++i) { res[i] = nullptr; requested[i] = false; retryAfterNs[i] = 0; }
    }
};

struct CudaRing : GpuRing {
    std::shared_ptr<RingState> state = std::make_shared<RingState>();
    bool pinned = false;
    int pinDevice = 0;
    ~CudaRing() override
    {
        std::lock_guard<std::mutex> lock(state->mu);
        state->dead = true;
        for (auto& o : state->owned) o.reset();
        for (auto& r : state->res) r = nullptr;
    }
};

// Makes one GPU's staging for a ring. Takes real time (cudaMalloc): never on a render thread. `err` says why not.
std::unique_ptr<DeviceRes> makeDeviceRes(int device, size_t capacity, std::string& err);

// The helper that makes the other GPUs' staging on request. Leaked on purpose, like the core's worker: the thread is
// detached and may still be waiting when the process exits.
struct Request { std::shared_ptr<RingState> ring; int device; };
std::mutex& gHelperMu = *new std::mutex;
std::condition_variable& gHelperCv = *new std::condition_variable;
std::deque<Request>& gHelperQueue = *new std::deque<Request>;
std::once_flag gHelperOnce;

void helperLoop()
{
    for (;;) {
        Request q;
        {
            std::unique_lock<std::mutex> lock(gHelperMu);
            gHelperCv.wait(lock, [] { return !gHelperQueue.empty(); });
            q = gHelperQueue.front();
            gHelperQueue.pop_front();
        }
        RingState& st = *q.ring;
        std::string err;
        std::unique_ptr<DeviceRes> made;
        {
            std::lock_guard<std::mutex> lock(st.mu);
            if (st.dead) continue;
            made = makeDeviceRes(q.device, st.capacity, err);
            if (made) {
                DeviceRes* raw = made.get();
                st.owned[q.device] = std::move(made);
                st.res[q.device].store(raw, std::memory_order_release);
                sender_log::write(sender_log::Level::Info, "frames now also come from GPU %d", q.device);
                continue;
            }
        }
        sender_log::write(sender_log::Level::Error, "%s: %s", describeDevice(q.device).c_str(), err.c_str());
        st.retryAfterNs[q.device].store(scfeed_now_ns() + kDeviceRetryNs, std::memory_order_relaxed);
        st.requested[q.device].store(false, std::memory_order_release);
    }
}

// Render thread, never waits: ask for `device`'s staging to be made, once, unless it failed a moment ago.
void requestDevice(const std::shared_ptr<RingState>& st, int device)
{
    if (device < 0 || device >= kMaxDevices) return;
    if (scfeed_now_ns() < st->retryAfterNs[device].load(std::memory_order_relaxed)) return;
    bool expected = false;
    if (!st->requested[device].compare_exchange_strong(expected, true, std::memory_order_acq_rel)) return;
    std::unique_lock<std::mutex> lock(gHelperMu, std::try_to_lock);
    if (!lock.owns_lock()) { st->requested[device].store(false, std::memory_order_release); return; }  // the next frame asks again
    std::call_once(gHelperOnce, [] { std::thread(helperLoop).detach(); });
    gHelperQueue.push_back({st, device});
    lock.unlock();
    gHelperCv.notify_one();
}

std::unique_ptr<DeviceRes> makeDeviceRes(int device, size_t capacity, std::string& err)
{
    std::unique_ptr<DeviceRes> d(new DeviceRes());
    d->device = device;
    cudaError_t e = cudaSetDevice(device);
    if (e != cudaSuccess) { err = cudaError("cudaSetDevice", e); return nullptr; }
    e = cudaStreamCreateWithFlags(&d->stream, cudaStreamNonBlocking);
    if (e != cudaSuccess) { d->stream = nullptr; err = "cannot make a staging buffer for the Feed (" + cudaError("cudaStreamCreate", e) + ")"; return nullptr; }
    e = cudaEventCreateWithFlags(&d->staged, cudaEventDisableTiming);
    if (e != cudaSuccess) { d->staged = nullptr; err = "cannot make a staging buffer for the Feed (" + cudaError("cudaEventCreate", e) + ")"; return nullptr; }
    cudaError_t lastErr = cudaSuccess;
    for (int i = 0; i < stagingCount(); ++i) {
        void* p = nullptr;
        cudaEvent_t ev = nullptr;
        lastErr = overGpuLimit(capacity) ? cudaErrorMemoryAllocation : cudaMalloc(&p, capacity);
        if (lastErr != cudaSuccess) break;
        lastErr = cudaEventCreateWithFlags(&ev, cudaEventDisableTiming);
        if (lastErr != cudaSuccess) { cudaFree(p); break; }
        cudaEventRecord(ev, d->stream);  // free from the start
        d->staging.push_back(p);
        d->stagingFree.push_back(ev);
    }
    if (d->staging.empty()) {
        err = lastErr == cudaErrorMemoryAllocation ? outOfGpuMemory(capacity)
                                                   : "cannot make a staging buffer for the Feed (" + cudaError("cudaMalloc", lastErr) + ")";
        cudaGetLastError();
        return nullptr;
    }
    sender_log::write(sender_log::Level::Info, "staging for frames from %s: %zu buffers of %zu bytes", describeDevice(device).c_str(), d->staging.size(), capacity);
    return d;
}

class CudaBackend : public Backend {
public:
    GpuRing* reserve(size_t capacity, std::string& err) override
    {
        int device = gFirstDevice.load(std::memory_order_acquire);
        if (device < 0) cudaGetDevice(&device);
        CudaRing* r = new CudaRing();
        r->state->capacity = capacity;
        std::unique_ptr<DeviceRes> made = makeDeviceRes(device, capacity, err);
        if (!made) {
            // The picture has already passed through on Resolve's stream; only the Feed goes without.
            cudaGetLastError();  // clear the sticky error so it is not blamed on Resolve
            delete r;
            return nullptr;
        }
        r->state->res[device].store(made.get(), std::memory_order_release);
        r->state->requested[device] = true;
        r->state->owned[device] = std::move(made);
        return r;
    }

    std::string attach(GpuRing* gpu, void* base, size_t bytes) override
    {
        // Portable: every GPU's copies may write into the Feed, not only the one that was current when it was pinned.
        const cudaError_t e = cudaHostRegister(base, bytes, cudaHostRegisterPortable);
        if (e != cudaSuccess) {
            cudaGetLastError();
            return "cannot pin the Feed's memory (" + cudaError("cudaHostRegister", e) + ")";
        }
        CudaRing* r = static_cast<CudaRing*>(gpu);
        cudaGetDevice(&r->pinDevice);  // the context that pinned it is the one to unpin from
        r->pinned = true;
        return "";
    }

    void detach(GpuRing* gpu, void* base) override
    {
        CudaRing* r = static_cast<CudaRing*>(gpu);
        if (r->pinned) {
            cudaSetDevice(r->pinDevice);
            cudaHostUnregister(base);
        }
        r->pinned = false;
    }
};

// One frame: the staging buffer picked in ready(), then the three queued steps in start().
class CudaCopier : public Copier {
public:
    CudaCopier(void* hostStream, const void* src, size_t srcRowBytes, int device)
        : host_((cudaStream_t)hostStream), src_(src), srcRowBytes_(srcRowBytes), device_(device) {}

    Ready ready(GpuRing* gpu) override
    {
        CudaRing* r = static_cast<CudaRing*>(gpu);
        // This frame's GPU has no staging in this ring yet: have it made (off this thread) and skip the frame.
        if (device_ < 0 || device_ >= kMaxDevices) return Ready::No;
        res_ = r->state->res[device_].load(std::memory_order_acquire);
        if (!res_) { requestDevice(r->state, device_); return Ready::No; }
        const int n = (int)res_->staging.size();
        for (int k = 0; k < n; ++k) {
            const int c = (res_->nextStaging + k) % n;
            if (cudaEventQuery(res_->stagingFree[(size_t)c]) == cudaSuccess) { staging_ = c; break; }  // a query, not a wait
        }
        cudaGetLastError();  // cudaEventQuery reports "not ready" as an error; do not leave it for Resolve to find
        if (staging_ < 0) return Ready::Busy;  // every staging buffer still has a copy in flight
        res_->nextStaging = (staging_ + 1) % n;
        return Ready::Yes;
    }

    std::string start(GpuRing*, const FrameCopy& copy) override
    {
        DeviceRes* d = res_;
        void* staging = d->staging[(size_t)staging_];
        cudaError_t e;
        int step = 1;
        // 1. On Resolve's stream: a private copy of the frame, so the copy to host memory can outlive this call.
        e = cudaMemcpy2DAsync(staging, copy.rowBytes, src_, srcRowBytes_, copy.rowBytes, (size_t)copy.height, cudaMemcpyDeviceToDevice, host_);
        if (e == cudaSuccess) { step = 2; e = cudaEventRecord(d->staged, host_); }
        // 2. On the Sender's stream, ordered after (1) by the event (the GPU waits, this thread does not).
        if (e == cudaSuccess) { step = 3; e = cudaStreamWaitEvent(d->stream, d->staged, 0); }
        if (e == cudaSuccess) { step = 4; e = cudaMemcpyAsync(copy.dstPixels, staging, copy.frameBytes, cudaMemcpyDeviceToHost, d->stream); }
        if (e == cudaSuccess) { step = 5; e = cudaEventRecord(d->stagingFree[(size_t)staging_], d->stream); }
        // 3. When the copy has finished, a callback on the Sender's stream publishes the slot.
        if (e == cudaSuccess) { step = 6; e = cudaLaunchHostFunc(d->stream, onCopied, copy.done); }
        if (e == cudaSuccess) return "";
        cudaGetLastError();
        return cudaError("the frame copy could not be queued", e) + " (frame on GPU " + std::to_string(device_) + ", staging on GPU " + std::to_string(d->device) +
               ", CUDA step " + std::to_string(step) + ")";
    }

private:
    cudaStream_t host_;
    const void* src_;
    size_t srcRowBytes_;
    int device_;
    DeviceRes* res_ = nullptr;
    int staging_ = -1;
};

}  // namespace

Backend& backend()
{
    static CudaBackend b;
    return b;
}

void logCudaSetup()
{
    int rt = 0, drv = 0, count = 0;
    cudaRuntimeGetVersion(&rt);
    cudaDriverGetVersion(&drv);
    cudaGetDeviceCount(&count);
    cudaGetLastError();
    sender_log::write(sender_log::Level::Info, "CUDA runtime %d.%d, driver supports %d.%d, %d GPU(s)", rt / 1000, rt % 1000 / 10, drv / 1000, drv % 1000 / 10, count);
    for (int i = 0; i < count; ++i) {
        cudaDeviceProp p{};
        if (cudaGetDeviceProperties(&p, i) == cudaSuccess)
            sender_log::write(sender_log::Level::Info, "GPU %d: %s, %zu MB, compute %d.%d", i, p.name, (size_t)(p.totalGlobalMem / 1000000), p.major, p.minor);
    }
    cudaGetLastError();
}

bool cudaPassthrough(void* hostStream, void* dst, size_t dstRowBytes, const void* src, size_t srcRowBytes, size_t widthBytes, size_t height)
{
    return cudaMemcpy2DAsync(dst, dstRowBytes, src, srcRowBytes, widthBytes, height, cudaMemcpyDeviceToDevice, (cudaStream_t)hostStream) == cudaSuccess;
}

bool feedSubmitCuda(void* hostStream, const void* src, size_t srcRowBytes, const FrameInfo& info)
{
    int device = deviceOf(src);
    // The runtime cannot always say (a frame Resolve allocated in a context of its own): then the GPU this thread is
    // working on, which is what every copy here used before the Sender knew about more than one.
    if (device < 0 && cudaGetDevice(&device) != cudaSuccess) { cudaGetLastError(); device = 0; }
    int none = -1;
    if (device >= 0) gFirstDevice.compare_exchange_strong(none, device, std::memory_order_acq_rel);  // the first ring is made for it
    CudaCopier copier(hostStream, src, srcRowBytes, device);
    return feedSubmit(info, copier);
}

}  // namespace scopecreep
