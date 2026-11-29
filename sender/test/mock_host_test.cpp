// Drives the built Sender plugin through a minimal fake OFX host that renders on the GPU API Resolve uses on the
// platform (CUDA on Linux and Windows, Metal on a Mac: test_gpu.h), and checks what comes out of the Feed with the
// C reader. No Resolve needed; a GPU is (an NVIDIA one for CUDA).
//
//   mock_host_test <path to scopecreep_sender.ofx>
//
// This checks the Sender against the Feed protocol and the rules of ADR 0003. It is not evidence about how
// Resolve itself behaves.
#include "ofxCore.h"
#include "ofxGPURender.h"
#include "ofxImageEffect.h"
#include "ofxImageEffectExt.h"
#include "ofxParam.h"
#include "ofxProperty.h"

#include "scopecreep_feed.h"
#include "../src/sender_log.h"
#include "test_gpu.h"
#include "test_platform.h"

#include <chrono>
#include <cstdarg>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <map>
#include <sstream>
#include <string>
#include <thread>
#include <vector>

// ---------------------------------------------------------------- a tiny OFX host

struct Val { std::string s; int i = 0; double d = 0; void* p = nullptr; };
struct Props { std::map<std::string, std::vector<Val>> m; };

static Val& at(Props* p, const char* n, int i)
{
    auto& v = p->m[n];
    if ((int)v.size() <= i) v.resize((size_t)i + 1);
    return v[(size_t)i];
}
static OfxStatus find(OfxPropertySetHandle h, const char* n, int i, Val** out)
{
    auto* p = (Props*)h;
    auto it = p->m.find(n);
    if (it == p->m.end() || (int)it->second.size() <= i) return kOfxStatErrUnknown;
    *out = &it->second[(size_t)i];
    return kOfxStatOK;
}
static OfxStatus setS(OfxPropertySetHandle h, const char* n, int i, const char* v) { at((Props*)h, n, i).s = v; return kOfxStatOK; }
static OfxStatus setP(OfxPropertySetHandle h, const char* n, int i, void* v) { at((Props*)h, n, i).p = v; return kOfxStatOK; }
static OfxStatus setD(OfxPropertySetHandle h, const char* n, int i, double v) { at((Props*)h, n, i).d = v; return kOfxStatOK; }
static OfxStatus setI(OfxPropertySetHandle h, const char* n, int i, int v) { at((Props*)h, n, i).i = v; return kOfxStatOK; }
static OfxStatus getS(OfxPropertySetHandle h, const char* n, int i, char** v) { Val* x; auto s = find(h, n, i, &x); if (s == kOfxStatOK) *v = (char*)x->s.c_str(); return s; }
static OfxStatus getP(OfxPropertySetHandle h, const char* n, int i, void** v) { Val* x; auto s = find(h, n, i, &x); if (s == kOfxStatOK) *v = x->p; return s; }
static OfxStatus getD(OfxPropertySetHandle h, const char* n, int i, double* v) { Val* x; auto s = find(h, n, i, &x); if (s == kOfxStatOK) *v = x->d; return s; }
static OfxStatus getI(OfxPropertySetHandle h, const char* n, int i, int* v) { Val* x; auto s = find(h, n, i, &x); if (s == kOfxStatOK) *v = x->i; return s; }

static std::map<std::string, Props*> gClips;
static Props gSrcImage, gDstImage, gEffectProps;

// Parameters: what the plugin defined (type and properties) and the value the "user" set (bool or choice index).
struct Param { std::string type; Props props; int value = 0; };
static std::map<std::string, Param> gParams;
static Props gParamSetProps;

static OfxStatus paramGetValue(OfxParamHandle h, ...)
{
    va_list ap;
    va_start(ap, h);
    int* out = va_arg(ap, int*);
    va_end(ap);
    *out = ((Param*)h)->value;
    return kOfxStatOK;
}

static const void* fetchSuite(OfxPropertySetHandle, const char* name, int)
{
    static OfxPropertySuiteV1 ps;
    static OfxImageEffectSuiteV1 es;
    static OfxParameterSuiteV1 prm;
    prm.paramDefine = [](OfxParamSetHandle, const char* type, const char* n, OfxPropertySetHandle* p) {
        gParams[n].type = type;
        if (p) *p = (OfxPropertySetHandle)&gParams[n].props;
        return kOfxStatOK;
    };
    prm.paramGetHandle = [](OfxParamSetHandle, const char* n, OfxParamHandle* h, OfxPropertySetHandle* p) {
        auto it = gParams.find(n);
        if (it == gParams.end()) return kOfxStatErrUnknown;
        *h = (OfxParamHandle)&it->second;
        if (p) *p = (OfxPropertySetHandle)&it->second.props;
        return kOfxStatOK;
    };
    prm.paramSetGetPropertySet = [](OfxParamSetHandle, OfxPropertySetHandle* p) { *p = (OfxPropertySetHandle)&gParamSetProps; return kOfxStatOK; };
    prm.paramGetValue = paramGetValue;
    prm.paramGetPropertySet = [](OfxParamHandle h, OfxPropertySetHandle* p) { *p = (OfxPropertySetHandle)&((Param*)h)->props; return kOfxStatOK; };
    es.getParamSet = [](OfxImageEffectHandle, OfxParamSetHandle* p) { *p = (OfxParamSetHandle)&gParamSetProps; return kOfxStatOK; };
    ps.propSetString = setS; ps.propSetPointer = setP; ps.propSetDouble = setD; ps.propSetInt = setI;
    ps.propGetString = getS; ps.propGetPointer = getP; ps.propGetDouble = getD; ps.propGetInt = getI;
    es.getPropertySet = [](OfxImageEffectHandle, OfxPropertySetHandle* p) { *p = (OfxPropertySetHandle)&gEffectProps; return kOfxStatOK; };
    es.clipDefine = [](OfxImageEffectHandle, const char* n, OfxPropertySetHandle* p) { gClips[n] = new Props; *p = (OfxPropertySetHandle)gClips[n]; return kOfxStatOK; };
    es.clipGetHandle = [](OfxImageEffectHandle, const char* n, OfxImageClipHandle* c, OfxPropertySetHandle* p) {
        *c = (OfxImageClipHandle)gClips[n];
        if (p) *p = (OfxPropertySetHandle)gClips[n];
        return kOfxStatOK;
    };
    es.clipGetImage = [](OfxImageClipHandle c, OfxTime, const OfxRectD*, OfxPropertySetHandle* p) {
        *p = (OfxPropertySetHandle)(c == (OfxImageClipHandle)gClips[kOfxImageEffectSimpleSourceClipName] ? &gSrcImage : &gDstImage);
        return kOfxStatOK;
    };
    es.clipReleaseImage = [](OfxPropertySetHandle) { return kOfxStatOK; };
    if (!std::strcmp(name, kOfxPropertySuite)) return &ps;
    if (!std::strcmp(name, kOfxImageEffectSuite)) return &es;
    if (!std::strcmp(name, kOfxParameterSuite)) return &prm;
    return nullptr;
}

// The index of `option` in a choice parameter the plugin defined, or -1.
static int choiceIndex(const char* param, const char* option)
{
    auto& opts = gParams[param].props.m[kOfxParamPropChoiceOption];
    for (size_t i = 0; i < opts.size(); ++i)
        if (opts[i].s == option) return (int)i;
    return -1;
}

// ---------------------------------------------------------------------- the test

static int gFails = 0;
#define CHECK(cond, what) do { if (cond) std::printf("  ok    %s\n", what); else { std::printf("  FAIL  %s  (%s:%d)\n", what, __FILE__, __LINE__); ++gFails; } } while (0)

static OfxPlugin* gPlugin = nullptr;
static OfxImageEffectHandle gEffect = (OfxImageEffectHandle)&gEffectProps;
// The whole text of a file, or "" when there is none.
static std::string slurp(const std::filesystem::path& p)
{
    std::ifstream in(p, std::ios::binary);
    std::ostringstream out;
    out << in.rdbuf();
    return out.str();
}
static bool has(const std::string& text, const std::string& needle) { return text.find(needle) != std::string::npos; }

// The Sender's log (#280): what is in it after a run, and that it cannot grow past its cap.
static void logChecks(const std::filesystem::path& dir)
{
    namespace sl = scopecreep::sender_log;
    std::printf("the Sender writes its own capped log\n");
    const std::string log = slurp(dir / sl::kFile);
    CHECK(!log.empty(), "a log file is written in the log folder");
    CHECK(has(log, " INFO sender: loaded "), "it records the load");
    CHECK(has(log, std::string(" gpu=") + testgpu::kApiName), "it records the GPU path");
    CHECK(has(log, "host name=MockHost resolve=unknown ofx_api=1.4"), "it records the host and OFX versions, and says unknown for a host that is not Resolve");
    CHECK(has(log, "created the Feed"), "it records the Feed being created");
    CHECK(has(log, "ring of 4 slots"), "it records ring growth");
    CHECK(has(log, "app connected") && has(log, "app disconnected"), "it records the app connecting and disconnecting");
    CHECK(has(log, " ERROR sender: Resolve is not rendering this effect with ") && has(log, " ERROR sender: Not enough GPU memory"), "it records the errors that are raised");
    size_t errors = 0;
    for (size_t at = log.find(" ERROR sender: Resolve is not rendering"); at != std::string::npos; at = log.find(" ERROR sender: Resolve is not rendering", at + 1)) ++errors;
    CHECK(errors == 1, "and records the same error once, not once per frame");

    const int resolve[4] = {21, 2, 0, 6};
    CHECK(sl::hostSummary("DaVinciResolve", "", resolve, 4, "1.4") == "host name=DaVinciResolve resolve=21.2.0.6 ofx_api=1.4",
          "Resolve's version is read from its OFX version numbers");
    CHECK(sl::hostSummary("DaVinciResolve", "", nullptr, 0, "") == "host name=DaVinciResolve resolve=unknown ofx_api=unknown", "and is unknown when the host gives none");

    // The cap: far more than it can hold goes in, the newest stays and the oldest is thrown away.
    const std::filesystem::path capDir = dir / "cap";
    std::filesystem::remove_all(capDir);
    const std::string filler(200, 'x');
    const int lines = 5000;  // about a megabyte
    bool wrote = true;
    for (int i = 0; i < lines; ++i) wrote &= sl::append(capDir.native(), sl::Level::Info, "line " + std::to_string(i) + " " + filler);
    const auto size = [&](const char* name) { std::error_code e; auto n = std::filesystem::file_size(capDir / name, e); return e ? 0 : (long)n; };
    CHECK(wrote, "a long run of lines is written");
    CHECK(size(sl::kFile) > 0 && size(sl::kPreviousFile) > 0, "it keeps a current and a previous page");
    CHECK(size(sl::kFile) + size(sl::kPreviousFile) <= sl::kCapBytes, "together they stay within the cap");
    const std::string newest = slurp(capDir / sl::kFile);
    CHECK(has(newest, "line " + std::to_string(lines - 1) + " "), "the newest line is kept");
    CHECK(!has(newest + slurp(capDir / sl::kPreviousFile), "line 0 "), "the oldest line is thrown away");
}

static double nowMs() { return std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now().time_since_epoch()).count(); }

// Is a parameter enabled (editable) in the host's UI? kOfxParamPropEnabled defaults to 1.
static bool enabled(const char* param)
{
    auto& v = gParams[param].props.m[kOfxParamPropEnabled];
    return v.empty() || v[0].i != 0;
}

// The user changes a parameter in the host's UI: the host stores the value, then tells the plugin.
static OfxStatus userSets(const char* param, int value)
{
    gParams[param].value = value;
    Props in;
    setS((OfxPropertySetHandle)&in, kOfxPropType, 0, kOfxTypeParameter);
    setS((OfxPropertySetHandle)&in, kOfxPropName, 0, param);
    setS((OfxPropertySetHandle)&in, kOfxPropChangeReason, 0, kOfxChangeUserEdited);
    setD((OfxPropertySetHandle)&in, kOfxPropTime, 0, 0.0);
    return gPlugin->mainEntry(kOfxActionInstanceChanged, gEffect, (OfxPropertySetHandle)&in, nullptr);
}

// A frame "Resolve rendered": on the GPU, rows `pitch` bytes apart (wider than the picture, as hosts may do, unless
// asked for the tight layout Resolve itself uses).
struct GpuFrame {
    int w, h;
    size_t pitch;
    void *src = nullptr, *dst = nullptr;
    std::vector<float> host;  // what the source holds, tightly packed

    GpuFrame(int w_, int h_, size_t extraPitch = 64) : w(w_), h(h_), pitch((size_t)w_ * 16 + extraPitch), host((size_t)w_ * h_ * 4)
    {
        src = testgpu::alloc(pitch * (size_t)h);
        dst = testgpu::alloc(pitch * (size_t)h);
    }
    void fill(unsigned seed)
    {
        for (size_t i = 0; i < host.size(); ++i) host[i] = (float)((i * 2654435761u + seed * 40503u) % 100003u) / 50000.0f - 0.5f;
        host[0] = -0.5f; host[1] = 7.25f; host[2] = 1e-40f; host[3] = 65504.0f;  // negative, over-range, denormal, huge
        testgpu::upload(src, pitch, host.data(), (size_t)w * 16, h);
        testgpu::zero(dst, pitch * (size_t)h);
    }
    bool passedThrough()
    {
        std::vector<float> out(host.size());
        testgpu::download(dst, pitch, out.data(), (size_t)w * 16, h);
        return std::memcmp(out.data(), host.data(), host.size() * 4) == 0;
    }
};

static void describeImages(void* src, void* dst, int w, int h, size_t pitch)
{
    for (Props* im : {&gSrcImage, &gDstImage}) {
        auto p = (OfxPropertySetHandle)im;
        setP(p, kOfxImagePropData, 0, im == &gSrcImage ? src : dst);
        const int b[4] = {0, 0, w, h};
        for (int i = 0; i < 4; ++i) setI(p, kOfxImagePropBounds, i, b[i]);
        setI(p, kOfxImagePropRowBytes, 0, (int)pitch);
        setS(p, kOfxImageEffectPropPixelDepth, 0, kOfxBitDepthFloat);
        setS(p, kOfxImageEffectPropComponents, 0, kOfxImageComponentRGBA);
    }
}

// One render call, as the host makes it. Returns the time spent inside the plugin in ms.
static double render(void* src, void* dst, int w, int h, size_t pitch, double time, bool gpu, bool thumbnail = false)
{
    describeImages(src, dst, w, h, pitch);
    setI((OfxPropertySetHandle)gClips[kOfxImageEffectSimpleSourceClipName], kOfxImageClipPropThumbnail, 0, thumbnail ? 1 : 0);
    Props in;
    setD((OfxPropertySetHandle)&in, kOfxPropTime, 0, time);
    const int win[4] = {0, 0, w, h};
    for (int i = 0; i < 4; ++i) setI((OfxPropertySetHandle)&in, kOfxImageEffectPropRenderWindow, i, win[i]);
    setI((OfxPropertySetHandle)&in, testgpu::kEnabledProp, 0, gpu ? 1 : 0);
    if (gpu) setP((OfxPropertySetHandle)&in, testgpu::kHandleProp, 0, testgpu::hostHandle());
    const double t0 = nowMs();
    const OfxStatus st = gPlugin->mainEntry(kOfxImageEffectActionRender, gEffect, (OfxPropertySetHandle)&in, nullptr);
    const double ms = nowMs() - t0;
    if (st != kOfxStatOK) { std::printf("  FAIL  render returned %d\n", st); ++gFails; }
    return ms;
}
static double render(GpuFrame& f, double time, bool thumbnail = false) { return render(f.src, f.dst, f.w, f.h, f.pitch, time, true, thumbnail); }

static bool isIdentity()
{
    Props in, out;
    setD((OfxPropertySetHandle)&in, kOfxPropTime, 0, 5.0);
    const OfxStatus st = gPlugin->mainEntry(kOfxImageEffectActionIsIdentity, gEffect, (OfxPropertySetHandle)&in, (OfxPropertySetHandle)&out);
    return st == kOfxStatOK && out.m[kOfxPropName][0].s == kOfxImageEffectSimpleSourceClipName && out.m[kOfxPropTime][0].d == 5.0;
}

// The Feed header as anyone can read it, without attaching as a reader.
static scfeed_header peek(const char* path)
{
    scfeed_header h;
    std::memset(&h, 0, sizeof h);
    scfeed_os_feed f;
    if (scfeed_os_open(&f, path) != SCFEED_OK) return h;
    if (f.size >= sizeof h) {
        if (void* m = scfeed_os_map(&f, sizeof h)) {
            std::memcpy(&h, m, sizeof h);
            scfeed_os_unmap(m, sizeof h);
        }
    }
    scfeed_os_close(&f);
    return h;
}

// Wait (the test may wait; the Sender may not) for the next frame in the Feed. Returns the slot or -1.
static int nextFrame(scfeed_reader& r, int timeoutMs = 2000)
{
    const double end = nowMs() + timeoutMs;
    while (nowMs() < end) {
        scfeed_reader_heartbeat(&r, scfeed_now_ns());
        const int i = scfeed_reader_claim(&r);
        if (i >= 0) return i;
        std::this_thread::sleep_for(std::chrono::milliseconds(1));
    }
    return -1;
}

// Wait (the test may wait; a render call may not) until `done()` holds. The Sender's worker thread does the slow
// work (building a ring, looking at another Resolve's Feed) after the render call has returned.
template <class F>
static bool waitFor(F done, int timeoutMs = 3000)
{
    const double end = nowMs() + timeoutMs;
    while (nowMs() < end) {
        if (done()) return true;
        std::this_thread::sleep_for(std::chrono::milliseconds(1));
    }
    return done();
}

// Re-open the Feed after the Sender replaced it (as the app does when it sees `retired`).
static bool reopen(scfeed_reader& r, const char* path)
{
    scfeed_reader_close(&r);
    return scfeed_reader_open(&r, path) == SCFEED_OK;
}

// Run as a second Resolve: another live process already owns the Feed. The Sender must join it as a guest
// (registered, no frames, no counters), and take the Feed over once the owner has quit.
static int guestTest(const char* feed)
{
    testos::OtherProcess first;  // "the first Resolve": alive until killed
    if (!first.start()) { std::printf("cannot start a second process\n"); return 2; }
    const uint64_t other = first.pid();
    scfeed_writer ow;
    if (scfeed_writer_create(&ow, feed, 4, 64 * 36 * 16, "other", "Resolve A") != SCFEED_OK) return 2;
    ow.hdr->sender_pid = other;
    scfeed_registry_add(ow.hdr, other, 1, 25.0, "Resolve A");
    scfeed_reader r;
    scfeed_reader_open(&r, feed);

    std::printf("a second Resolve joins the Feed as a guest\n");
    CHECK(gPlugin->mainEntry(kOfxActionLoad, nullptr, nullptr, nullptr) == kOfxStatOK, "load");
    setD((OfxPropertySetHandle)&gEffectProps, kOfxImageEffectPropFrameRate, 0, 50.0);
    CHECK(gPlugin->mainEntry(kOfxActionCreateInstance, gEffect, nullptr, nullptr) == kOfxStatOK, "create instance");
    CHECK(scfeed_load32(&r.hdr->retired) == 0 && r.hdr->sender_pid == other, "the Feed is not replaced");
    GpuFrame f(64, 36);
    f.fill(1);
    render(f, 7.0);
    CHECK(f.passedThrough(), "the picture passes through unchanged");
    std::this_thread::sleep_for(std::chrono::milliseconds(50));
    CHECK(r.hdr->next_sequence == 0 && scfeed_reader_claim(&r) < 0, "the guest copies nothing");
    CHECK(r.hdr->renders_total == 0, "and does not touch the owner's counters");
    const int e = scfeed_registry_find(r.hdr, scfeed_pid(), 1);
    CHECK(e >= 0 && r.hdr->registry[e].renders == 1 && r.hdr->registry[e].frame_rate == 50.0, "its instance and render are registered");

    std::printf("the first Resolve quits\n");
    first.kill();
    std::this_thread::sleep_for(std::chrono::milliseconds(1100));
    f.fill(2);
    const double takeoverCall = render(f, 8.0);
    CHECK(takeoverCall < 5.0, "the render call that notices the owner has gone returns at once: the Feed is not looked at on the render thread");
    CHECK(waitFor([&] { return scfeed_load32(&r.hdr->retired) == 1; }), "within a second the guest takes the Feed over");
    CHECK(reopen(r, feed), "the app re-attaches");
    CHECK(r.hdr->sender_pid == scfeed_pid(), "the Feed is now this Resolve's");
    CHECK(scfeed_registry_find(r.hdr, scfeed_pid(), 1) >= 0 && scfeed_registry_find(r.hdr, other, 1) < 0, "listing only its own instances");
    f.fill(3);
    render(f, 9.0);  // asks for the ring
    CHECK(waitFor([&] { return scfeed_load32(&r.hdr->retired) == 1; }), "the first frame makes the ring");
    reopen(r, feed);
    f.fill(4);
    render(f, 10.0);
    const int i = nextFrame(r);
    CHECK(i >= 0 && scfeed_slot_at(r.hdr, (uint32_t)i)->frame_time == 10.0, "and it sends frames");
    scfeed_reader_close(&r);
    gPlugin->mainEntry(kOfxActionDestroyInstance, gEffect, nullptr, nullptr);
    scfeed_writer_close(&ow);
    testos::removeFeed(feed);
    std::printf(gFails ? "\nSender guest test: %d FAILED\n" : "\nSender guest test: all passed\n", gFails);
    return gFails ? 1 : 0;
}

int main(int argc, char** argv)
{
    if (testos::OtherProcess::isChild(argc, argv)) return testos::OtherProcess::childMain();
    testos::unbufferedLines();
    if (argc < 2) { std::printf("usage: mock_host_test <path to .ofx> [--guest]\n"); return 2; }
    const bool guest = argc > 2 && !std::strcmp(argv[2], "--guest");
    const std::string feedPath = testos::privateFeedPath();
    const char* feed = feedPath.c_str();
    testos::setEnv(SCFEED_PATH_ENV, feed);
    testos::removeFeed(feed);
    const std::filesystem::path logDir = std::filesystem::temp_directory_path() / ("scopecreep-sender-log-test-" + std::to_string(scfeed_pid()));
    std::filesystem::remove_all(logDir);
    testos::setEnv(scopecreep::sender_log::kFolderEnv, logDir.string().c_str());
    std::string gpuError;
    if (!testgpu::init(gpuError)) { std::printf("%s\n", gpuError.c_str()); return 2; }

    testos::Plugin plugin;
    std::string loadError;
    if (!testos::loadPlugin(argv[1], plugin, loadError)) { std::printf("%s\n", loadError.c_str()); return 2; }
    auto count = plugin.count;
    auto get = plugin.get;

    std::printf("the plugin identifies itself\n");
    CHECK(count && count() == 1, "the bundle exports exactly one plugin (no second entry)");
    CHECK(get(1) == nullptr, "there is no second entry point");
    gPlugin = get(0);
    CHECK(std::string(gPlugin->pluginIdentifier) == "com.scopecreep.sender", "plugin identifier com.scopecreep.sender");
    Props hostProps;
    setS((OfxPropertySetHandle)&hostProps, kOfxPropName, 0, "MockHost");
    setS((OfxPropertySetHandle)&hostProps, kOfxPropVersionLabel, 0, "9.9");
    setI((OfxPropertySetHandle)&hostProps, kOfxPropAPIVersion, 0, 1);
    setI((OfxPropertySetHandle)&hostProps, kOfxPropAPIVersion, 1, 4);
    OfxHost host{(OfxPropertySetHandle)&hostProps, fetchSuite};
    gPlugin->setHost(&host);
    if (guest) {
        gPlugin->mainEntry(kOfxActionDescribe, gEffect, nullptr, nullptr);
        Props gctx;
        gPlugin->mainEntry(kOfxImageEffectActionDescribeInContext, gEffect, (OfxPropertySetHandle)&gctx, nullptr);
        return guestTest(feed);
    }
    CHECK(gPlugin->mainEntry(kOfxActionLoad, nullptr, nullptr, nullptr) == kOfxStatOK, "load");
    CHECK(gPlugin->mainEntry(kOfxActionDescribe, gEffect, nullptr, nullptr) == kOfxStatOK, "describe");
    CHECK(gEffectProps.m[kOfxPropLabel][0].s == "ScopeCreep", "label is 'ScopeCreep'");
    CHECK(gEffectProps.m[kOfxImageEffectPluginPropGrouping][0].s == "ScopeCreep", "group is 'ScopeCreep'");

    CHECK(gEffectProps.m[testgpu::kSupportedProp][0].s == "true", (std::string("declares Resolve's ") + testgpu::kApiName + " render path").c_str());
#ifndef __APPLE__
    CHECK(gEffectProps.m[kOfxImageEffectPropCudaStreamSupported][0].s == "true", "declares CUDA stream support");
#endif
    {
        auto& contexts = gEffectProps.m[kOfxImageEffectPropSupportedContexts];
        bool filter = false, general = false;
        for (auto& c : contexts) { filter |= c.s == kOfxImageEffectContextFilter; general |= c.s == kOfxImageEffectContextGeneral; }
        CHECK(filter && general, "declares the Filter and General contexts (Resolve's timeline node asks for General)");
    }
    Props ctx;
    gPlugin->mainEntry(kOfxImageEffectActionDescribeInContext, gEffect, (OfxPropertySetHandle)&ctx, nullptr);
    setD((OfxPropertySetHandle)&gEffectProps, kOfxImageEffectPropFrameRate, 0, 24.0);
    CHECK(gPlugin->mainEntry(kOfxActionCreateInstance, gEffect, nullptr, nullptr) == kOfxStatOK, "create instance");

    GpuFrame f(64, 36);

    std::printf("with no app attached the Sender does no work\n");
    scfeed_header h = peek(feed);
    CHECK(h.magic == SCFEED_MAGIC && h.version_major == SCFEED_VERSION_MAJOR, "a Feed is published as soon as the Sender is loaded");
    CHECK(std::string(h.sender_name) == "ScopeCreep", "the Feed names the Sender");
    CHECK(std::string(h.host_name) == "MockHost 9.9", "the Feed names the host");
    CHECK(h.slot_count == 0, "no ring has been allocated");
    CHECK(isIdentity(), "the Sender reports itself as an identity");
    f.fill(1);
    render(f, 10.0);  // a host that renders anyway
    CHECK(f.passedThrough(), "the picture passes through unchanged");
    h = peek(feed);
    CHECK(h.slot_count == 0 && h.frames_published == 0 && h.next_sequence == 0, "nothing was copied and no ring was made");
    CHECK(h.renders_idle == 1 && h.renders_total == 1, "the render was counted as idle");

    std::printf("an app attaches\n");
    scfeed_reader r;
    CHECK(scfeed_reader_open(&r, feed) == SCFEED_OK, "the reader opens the Feed");
    CHECK(!isIdentity(), "the Sender stops reporting identity");
    f.fill(2);
    render(f, 11.0, true);
    CHECK(f.passedThrough(), "a thumbnail render passes through");
    h = peek(feed);
    CHECK(h.renders_thumbnail == 1 && h.slot_count == 0 && h.next_sequence == 0, "a thumbnail render is ignored");
    f.fill(3);
    const double firstCall = render(f, 12.0);
    CHECK(f.passedThrough(), "the picture passes through unchanged while the ring is made");
    CHECK(firstCall < 5.0, "the render call that needs a ring does not build it (no cudaMalloc, no pinning on the render thread)");
    CHECK(waitFor([&] { return scfeed_load32(&r.hdr->retired) == 1; }), "the first frame makes the ring: the old Feed file is marked retired");
    CHECK(reopen(r, feed), "the reader re-attaches to the new Feed");
    CHECK(r.hdr->slot_count == 4 && r.hdr->slot_capacity >= 64 * 36 * 16, "the new Feed has a ring that fits the frame");
    waitFor([&] { return r.hdr->renders_total == 3; });  // the counters are carried over when the new Feed becomes current
    CHECK(r.hdr->renders_total == 3 && r.hdr->renders_idle == 1 && r.hdr->renders_thumbnail == 1, "the counters carry over to the new Feed");
    {
        const int e = scfeed_registry_find(r.hdr, scfeed_pid(), 1);
        CHECK(e >= 0, "the instance is listed in the registry, and the listing carries over to the new Feed");
        CHECK(e >= 0 && r.hdr->registry[e].frame_rate == 24.0 && std::string(r.hdr->registry[e].host_name) == "MockHost 9.9", "with its timeline rate and host");
        CHECK(e >= 0 && r.hdr->registry[e].renders == 2 && r.hdr->registry[e].last_frame_time == 12.0, "every render but the thumbnail is recorded against it");
    }

    std::printf("frames reach the Feed bit for bit\n");
    bool exact = true, meta = true, through = true;
    for (int k = 0; k < 3; ++k) {
        f.fill(10 + (unsigned)k);
        render(f, 100.0 + k);
        through &= f.passedThrough();
        const int i = nextFrame(r);
        if (i < 0) { exact = meta = false; break; }
        scfeed_slot* s = scfeed_slot_at(r.hdr, (uint32_t)i);
        meta &= s->sequence == (uint64_t)k + 1 && s->width == 64 && s->height == 36 && s->row_bytes == 64 * 16 && s->row_order == SCFEED_ROWS_BOTTOM_UP &&
                s->pixel_format == SCFEED_PIXEL_RGBA32F && s->data_bytes == 64 * 36 * 16 && s->frame_time == 100.0 + k && s->frame_rate == 24.0 &&
                s->sender_instance == 1 && s->render_ns != 0 && s->publish_ns >= s->render_ns;
        exact &= std::memcmp(scfeed_slot_pixels(r.hdr, (uint32_t)i), f.host.data(), f.host.size() * 4) == 0;
        scfeed_reader_release(&r, i);
    }
    CHECK(exact, "three frames arrive with every value identical (negative, over-range, denormal included)");
    CHECK(meta, "each frame carries its size, format, frame number, frame rate, instance, sequence and times");
    CHECK(through, "the picture still passes through unchanged");

    std::printf("a frame laid out as Resolve lays it out (rows tight, no padding) arrives bit for bit\n");
    {
        GpuFrame tight(64, 36, 0);
        tight.fill(20);
        render(tight, 120.0);
        const int i = nextFrame(r);
        CHECK(i >= 0 && std::memcmp(scfeed_slot_pixels(r.hdr, (uint32_t)i), tight.host.data(), tight.host.size() * 4) == 0, "every value identical");
        if (i >= 0) scfeed_reader_release(&r, i);
        CHECK(tight.passedThrough(), "the picture still passes through unchanged");
    }

    std::printf("the render call does not wait for the copy\n");
    {
        f.fill(21);
        testgpu::keepBusy();  // the GPU is busy for about 100 ms: nothing queued behind it can finish before then
        const uint64_t published = scfeed_load64(&r.hdr->frames_published);
        const double call = render(f, 130.0);
        CHECK(call < 5.0, "the render call returns at once while the GPU is busy");
        CHECK(scfeed_load64(&r.hdr->frames_published) == published, "the frame is not in the Feed yet when it returns: the copy is still running");
        const int i = nextFrame(r);
        CHECK(i >= 0 && scfeed_slot_at(r.hdr, (uint32_t)i)->frame_time == 130.0 &&
                  std::memcmp(scfeed_slot_pixels(r.hdr, (uint32_t)i), f.host.data(), f.host.size() * 4) == 0,
              "when the GPU gets to it, the frame is published, bit for bit");
        if (i >= 0) scfeed_reader_release(&r, i);
        CHECK(f.passedThrough(), "the picture still passes through unchanged");
    }

    std::printf("a Colour Setup set by hand on the Sender node travels with each frame\n");
    CHECK(gParams["colourSetupManual"].type == kOfxParamTypeBoolean, "a 'Set Colour Setup manually' switch is defined");
    CHECK(gParams["colourSetupManual"].props.m[kOfxParamPropDefault].size() == 1 && gParams["colourSetupManual"].props.m[kOfxParamPropDefault][0].i == 0, "it is off by default: the project's Colour Setup is used");
    CHECK(gParams["timelineColourSpace"].type == kOfxParamTypeChoice && choiceIndex("timelineColourSpace", "DaVinci WG/Intermediate") >= 0 &&
              choiceIndex("timelineColourSpace", "ACEScct") >= 0,
          "a Timeline Colour Space choice is defined, with Resolve's names");
    CHECK(gParams["outputColourSpace"].type == kOfxParamTypeChoice && choiceIndex("outputColourSpace", "P3-D65") >= 0 &&
              choiceIndex("outputColourSpace", "Rec.709 Gamma 2.4") >= 0,
          "an Output Colour Space choice is defined");
    CHECK(choiceIndex("levels", "Video") >= 0 && choiceIndex("levels", "Full") >= 0, "a Levels choice is defined");
    CHECK(choiceIndex("acesVersion", "ACES 2.0") == 0 && choiceIndex("acesVersion", "ACES 1.3") >= 0, "an ACES version choice is defined, 2.0 first");
    const char* const manualControls[] = {"timelineColourSpace", "outputColourSpace", "levels", "acesVersion"};
    auto controlsEnabled = [&](bool want) {
        bool ok = true;
        for (const char* c : manualControls) ok &= enabled(c) == want;
        return ok;
    };
    CHECK(controlsEnabled(false), "switched off: the manual controls are greyed out from the start");
    CHECK(userSets("colourSetupManual", 1) == kOfxStatOK && controlsEnabled(true), "switched on: the manual controls can be edited");
    CHECK(userSets("colourSetupManual", 0) == kOfxStatOK && controlsEnabled(false), "switched off again: greyed out again");
    {
        auto valuesAre = [&](const char* tl, const char* out, const char* lev, const char* aces) {
            return gParams["timelineColourSpace"].value == choiceIndex("timelineColourSpace", tl) &&
                   gParams["outputColourSpace"].value == choiceIndex("outputColourSpace", out) && gParams["levels"].value == choiceIndex("levels", lev) &&
                   gParams["acesVersion"].value == choiceIndex("acesVersion", aces);
        };
        userSets("colourSetupManual", 1);
        userSets("timelineColourSpace", choiceIndex("timelineColourSpace", "ACEScct"));
        userSets("outputColourSpace", choiceIndex("outputColourSpace", "Rec.2100 ST2084"));
        userSets("levels", choiceIndex("levels", "Full"));
        userSets("acesVersion", choiceIndex("acesVersion", "ACES 1.3"));
        userSets("colourSetupManual", 0);
        CHECK(valuesAre("ACEScct", "Rec.2100 ST2084", "Full", "ACES 1.3"), "switched off: the values set by hand are kept, only greyed out");
        userSets("colourSetupManual", 1);
        CHECK(valuesAre("ACEScct", "Rec.2100 ST2084", "Full", "ACES 1.3") && controlsEnabled(true), "switched on again: the same values come back, not defaults");
        // The project is closed and opened again: the host restores the saved values, then creates the instance.
        gPlugin->mainEntry(kOfxActionDestroyInstance, gEffect, nullptr, nullptr);
        for (const char* c : manualControls) gParams[c].props.m.erase(kOfxParamPropEnabled);
        CHECK(gPlugin->mainEntry(kOfxActionCreateInstance, gEffect, nullptr, nullptr) == kOfxStatOK, "the project is opened again");
        CHECK(valuesAre("ACEScct", "Rec.2100 ST2084", "Full", "ACES 1.3") && controlsEnabled(true), "the saved values and switch are left as saved, editable");
        userSets("colourSetupManual", 0);
        gPlugin->mainEntry(kOfxActionDestroyInstance, gEffect, nullptr, nullptr);
        for (const char* c : manualControls) gParams[c].props.m.erase(kOfxParamPropEnabled);
        gPlugin->mainEntry(kOfxActionCreateInstance, gEffect, nullptr, nullptr);
        CHECK(valuesAre("ACEScct", "Rec.2100 ST2084", "Full", "ACES 1.3") && controlsEnabled(false), "saved with the switch off: values kept, greyed out from the start");
        for (const char* c : {"timelineColourSpace", "outputColourSpace", "levels", "acesVersion"}) gParams[c].value = 0;
    }
    auto frameColour = [&](double t, uint32_t* provenance) {
        f.fill(30);
        render(f, t);
        const int k = nextFrame(r);
        std::string text;
        *provenance = 99;
        if (k >= 0) {
            const scfeed_slot* s = scfeed_slot_at(r.hdr, (uint32_t)k);
            *provenance = s->colour_setup_provenance;
            text.assign((const char*)s->colour_setup, s->colour_setup_bytes);
            scfeed_reader_release(&r, k);
        }
        return text;
    };
    uint32_t prov = 0;
    std::string text = frameColour(150.0, &prov);
    CHECK(prov == SCFEED_PROVENANCE_NONE && text.empty(), "switched off: the frame carries no Colour Setup of the Sender's own");
    gParams["colourSetupManual"].value = 1;
    gParams["timelineColourSpace"].value = choiceIndex("timelineColourSpace", "ACEScct");
    gParams["outputColourSpace"].value = choiceIndex("outputColourSpace", "P3-D65");
    gParams["levels"].value = choiceIndex("levels", "Full");
    gParams["acesVersion"].value = choiceIndex("acesVersion", "ACES 1.3");
    text = frameColour(151.0, &prov);
    CHECK(prov == SCFEED_PROVENANCE_MANUAL, "switched on: the frame's Colour Setup is marked manual");
    CHECK(text == "timeline=ACEScct\noutput=P3-D65\nlevels=full\naces_version=1.3\n", "and says exactly what was set");
    gParams["timelineColourSpace"].value = choiceIndex("timelineColourSpace", "DaVinci WG/Intermediate");
    gParams["outputColourSpace"].value = choiceIndex("outputColourSpace", "Rec.709 Gamma 2.4");
    gParams["levels"].value = choiceIndex("levels", "Video");
    text = frameColour(152.0, &prov);
    CHECK(text == "timeline=DaVinci WG/Intermediate\noutput=Rec.709 Gamma 2.4\nlevels=video\n", "a non-ACES timeline sends no ACES version");
    gParams["colourSetupManual"].value = 0;
    text = frameColour(153.0, &prov);
    CHECK(prov == SCFEED_PROVENANCE_NONE && text.empty(), "switched off again: back to none");

    std::printf("the Sender never waits for a slow app\n");
    const uint64_t pub0 = scfeed_load64(&r.hdr->frames_published), busy0 = scfeed_load64(&r.hdr->drops_busy), over0 = scfeed_load64(&r.hdr->drops_overwritten);
    double worst = 0;
    for (int k = 0; k < 60; ++k) {  // the app reads nothing
        const double ms = render(f, 200.0 + k);
        if (ms > worst) worst = ms;
        scfeed_reader_heartbeat(&r, scfeed_now_ns());
    }
    testgpu::syncHost();
    std::this_thread::sleep_for(std::chrono::milliseconds(300));
    const uint64_t pub = scfeed_load64(&r.hdr->frames_published) - pub0, busy = scfeed_load64(&r.hdr->drops_busy) - busy0, over = scfeed_load64(&r.hdr->drops_overwritten) - over0;
    std::printf("        60 renders: worst call %.3f ms, %llu copied, %llu overwritten unread, %llu skipped busy\n", worst, (unsigned long long)pub,
                (unsigned long long)over, (unsigned long long)busy);
    CHECK(worst < 5.0, "no render call took as long as 5 ms");
    CHECK(pub + busy == 60, "every frame was either copied or counted as skipped");
    CHECK(over >= pub - 4, "unread frames were overwritten and counted");
    int waiting = 0, i;
    double newest = 0;
    while ((i = scfeed_reader_claim(&r)) >= 0) {
        newest = scfeed_slot_at(r.hdr, (uint32_t)i)->frame_time;
        scfeed_reader_release(&r, i);
        ++waiting;
    }
    CHECK(waiting >= 1 && waiting <= 4 && newest >= 200.0, "the ring holds the newest frames");

    std::printf("a larger frame replaces the ring\n");
    GpuFrame big(128, 72);
    big.fill(50);
    const uint64_t busyBefore = scfeed_load64(&r.hdr->drops_busy);
    const double growCall = render(big, 300.0);
    CHECK(growCall < 5.0, "the render call that sees a larger frame returns at once: the new ring is built off the render thread");
    CHECK(waitFor([&] { return scfeed_load32(&r.hdr->retired) == 1; }), "the Feed is replaced");
    CHECK(big.passedThrough(), "the larger picture passes through while the ring is built");
    CHECK(scfeed_load64(&r.hdr->drops_busy) == busyBefore + 1, "the frame that could not be fed is counted as dropped (Sender busy)");
    CHECK(reopen(r, feed) && r.hdr->slot_capacity >= 128 * 72 * 16, "the new ring fits the larger frame");
    waitFor([&] { return scfeed_load64(&r.hdr->drops_busy) > busyBefore; });  // the new Feed is current once the counters have carried over
    big.fill(51);
    render(big, 301.0);
    i = nextFrame(r);
    CHECK(i >= 0 && scfeed_slot_at(r.hdr, (uint32_t)i)->width == 128 && std::memcmp(scfeed_slot_pixels(r.hdr, (uint32_t)i), big.host.data(), big.host.size() * 4) == 0,
          "the larger frame arrives bit for bit");
    if (i >= 0) scfeed_reader_release(&r, i);
    CHECK(big.passedThrough(), "the larger picture passes through unchanged");

    std::printf("a render that is not on the GPU is passed through, not fed\n");
    std::vector<float> cpuSrc((size_t)64 * 36 * 4, 0.25f), cpuDst(cpuSrc.size(), 0.0f);
    render(cpuSrc.data(), cpuDst.data(), 64, 36, 64 * 16, 400.0, false);
    CHECK(cpuSrc == cpuDst, "the picture passes through unchanged");
    CHECK(scfeed_load64(&r.hdr->renders_unsupported) == 1, "the render is counted as unsupported");
    CHECK(std::strstr(r.hdr->sender_error, testgpu::kApiName) != nullptr, "the Feed says why no frames are sent");
    big.fill(52);
    render(big, 401.0);
    i = nextFrame(r);
    CHECK(i >= 0 && r.hdr->sender_error[0] == 0, "the message clears when frames flow again");
    if (i >= 0) scfeed_reader_release(&r, i);

    if (testgpu::kHasStagingLimit) {
        std::printf("the GPU has no memory for a larger frame's staging buffer\n");
        GpuFrame huge(512, 288);  // 2.4 MB a frame
        testos::setEnv("SCOPECREEP_SENDER_GPU_LIMIT_MB", "1");
        huge.fill(60);
        const double call = render(huge, 450.0);
        CHECK(call < 5.0, "the render call returns at once");
        CHECK(huge.passedThrough(), "the picture passes through unchanged: Resolve is unaffected");
        CHECK(waitFor([&] { return std::strstr(r.hdr->sender_error, "Not enough GPU memory") != nullptr; }), "the Feed says the Sender is short of GPU memory");
        CHECK(std::strstr(r.hdr->sender_error, "needs about 3 MB") != nullptr, "and roughly how much it needs");
        CHECK(scfeed_load32(&r.hdr->retired) == 0, "the Feed it had stays in place");
        for (int k = 0; k < 5; ++k) render(huge, 451.0 + k);
        CHECK(huge.passedThrough() && scfeed_reader_claim(&r) < 0, "later frames pass through, unfed, and no ring is tried within the retry time");
        testos::setEnv("SCOPECREEP_SENDER_GPU_LIMIT_MB", nullptr);  // memory frees up
        for (int k = 0; k < 51; ++k) {  // the app stays attached meanwhile
            scfeed_reader_heartbeat(&r, scfeed_now_ns());
            std::this_thread::sleep_for(std::chrono::milliseconds(100));
        }
        huge.fill(61);
        render(huge, 460.0);
        CHECK(waitFor([&] { return scfeed_load32(&r.hdr->retired) == 1; }), "after a few seconds the Sender tries again and makes the ring");
        CHECK(reopen(r, feed) && r.hdr->sender_error[0] == 0, "the new Feed has no error");
        waitFor([&] { return scfeed_load64(&r.hdr->renders_total) > 0; });
        huge.fill(62);
        render(huge, 461.0);
        i = nextFrame(r);
        CHECK(i >= 0 && std::memcmp(scfeed_slot_pixels(r.hdr, (uint32_t)i), huge.host.data(), huge.host.size() * 4) == 0, "and frames flow again, bit for bit");
        if (i >= 0) scfeed_reader_release(&r, i);
    }

    std::printf("the app quits\n");
    scfeed_reader_close(&r);
    CHECK(isIdentity(), "the Sender reports identity again");
    h = peek(feed);
    const uint64_t publishedBefore = h.frames_published, idleBefore = h.renders_idle;
    big.fill(53);
    for (int k = 0; k < 5; ++k) render(big, 500.0 + k);
    testgpu::syncHost();
    std::this_thread::sleep_for(std::chrono::milliseconds(100));
    h = peek(feed);
    CHECK(h.frames_published == publishedBefore, "nothing is copied");
    CHECK(h.renders_idle == idleBefore + 5, "the renders are counted as idle");
    CHECK(big.passedThrough(), "the picture passes through unchanged");

    std::printf("the app is killed while holding a frame\n");
    CHECK(scfeed_reader_open(&r, feed) == SCFEED_OK, "an app attaches again");
    big.fill(54);
    render(big, 600.0);
    i = nextFrame(r);
    CHECK(i >= 0, "it is reading a frame");
    scfeed_store64(&r.hdr->reader_heartbeat_ns, scfeed_now_ns() - 2 * SCFEED_READER_TIMEOUT_NS);  // no more heartbeats, no clean exit
    CHECK(isIdentity(), "within a second the Sender is an identity again");
    worst = 0;
    for (int k = 0; k < 20; ++k) {
        const double ms = render(big, 601.0 + k);
        if (ms > worst) worst = ms;
    }
    CHECK(worst < 5.0 && big.passedThrough(), "renders carry on, quickly, with the picture unchanged");
    scfeed_reader r2;
    CHECK(scfeed_reader_open(&r2, feed) == SCFEED_OK, "a restarted app attaches");
    int got = 0;
    for (int k = 0; k < 8; ++k) {  // at playback pace, reading each frame: the ring cycles through all four slots
        big.fill(55 + (unsigned)k);
        render(big, 700.0 + k);
        i = nextFrame(r2, 500);
        if (i >= 0 && scfeed_slot_at(r2.hdr, (uint32_t)i)->frame_time == 700.0 + k) ++got;
        if (i >= 0) scfeed_reader_release(&r2, i);
    }
    CHECK(got == 8, "and gets every frame through every slot, including the one the killed app held");
    scfeed_reader_close(&r2);

    gPlugin->mainEntry(kOfxActionDestroyInstance, gEffect, nullptr, nullptr);
    testos::removeFeed(feed);
    logChecks(logDir);
    std::filesystem::remove_all(logDir);
    std::printf(gFails ? "\nSender test: %d FAILED\n" : "\nSender test: all passed\n", gFails);
    return gFails ? 1 : 0;
}
