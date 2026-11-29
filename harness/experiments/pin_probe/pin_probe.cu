// Does cudaHostRegister accept a view of a paging-file-backed named mapping (as the Feed uses on Windows)?
#include <windows.h>
#include <cuda_runtime.h>
#include <cstdio>
#include <cstring>

static int probe(unsigned long long bytes) {
    char name[64];
    snprintf(name, sizeof name, "Local\\scopecreep-pinprobe-%llu", bytes);
    HANDLE s = CreateFileMappingA(INVALID_HANDLE_VALUE, NULL, PAGE_READWRITE, (DWORD)(bytes >> 32), (DWORD)bytes, name);
    if (!s) { printf("  CreateFileMapping failed: %lu\n", GetLastError()); return 1; }
    void* p = MapViewOfFile(s, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, (SIZE_T)bytes);
    if (!p) { printf("  MapViewOfFile failed: %lu\n", GetLastError()); return 1; }
    printf("  view at %p (page aligned: %s)\n", p, ((uintptr_t)p & 4095) ? "no" : "yes");

    cudaError_t e = cudaHostRegister(p, (size_t)bytes, cudaHostRegisterDefault);
    printf("  cudaHostRegister(Default): %s (%d)\n", cudaGetErrorString(e), (int)e);
    if (e != cudaSuccess) return 2;

    unsigned int flags = 0;
    cudaHostGetFlags(&flags, p);
    printf("  cudaHostGetFlags: 0x%x\n", flags);

    // Async device->host copy straight into the pinned view, as the Sender does.
    void* d = nullptr;
    size_t n = bytes < (64ull << 20) ? (size_t)bytes : (64ull << 20);
    if ((e = cudaMalloc(&d, n)) != cudaSuccess) { printf("  cudaMalloc: %s\n", cudaGetErrorString(e)); return 3; }
    cudaMemset(d, 0xAB, n);
    cudaStream_t st; cudaStreamCreateWithFlags(&st, cudaStreamNonBlocking);
    cudaEvent_t a, b; cudaEventCreate(&a); cudaEventCreate(&b);
    cudaEventRecord(a, st);
    e = cudaMemcpyAsync(p, d, n, cudaMemcpyDeviceToHost, st);
    cudaEventRecord(b, st);
    cudaStreamSynchronize(st);
    float ms = 0; cudaEventElapsedTime(&ms, a, b);
    printf("  cudaMemcpyAsync D2H %zu MB: %s, %.2f ms (%.1f GB/s)\n", n >> 20, cudaGetErrorString(e), ms, n / (ms * 1e6));

    // A second, independent view (as the app would map it) sees the bytes.
    HANDLE s2 = OpenFileMappingA(FILE_MAP_READ, FALSE, name);
    const unsigned char* q = s2 ? (const unsigned char*)MapViewOfFile(s2, FILE_MAP_READ, 0, 0, n) : nullptr;
    bool ok = q && q[0] == 0xAB && q[n - 1] == 0xAB;
    printf("  second view sees copied bytes: %s\n", ok ? "yes" : "NO");

    e = cudaHostUnregister(p);
    printf("  cudaHostUnregister: %s\n", cudaGetErrorString(e));
    cudaFree(d);
    if (q) UnmapViewOfFile(q);
    if (s2) CloseHandle(s2);
    UnmapViewOfFile(p);
    CloseHandle(s);
    return ok ? 0 : 4;
}

int main() {
    int rt = 0, drv = 0;
    cudaRuntimeGetVersion(&rt); cudaDriverGetVersion(&drv);
    cudaDeviceProp prop; cudaGetDeviceProperties(&prop, 0);
    printf("runtime %d, driver %d, device %s\n", rt, drv, prop.name);
    // 4 MB, then a UHD RGBA float ring of 3 slots (header + 3 x (4 KB + 3840*2160*16)).
    unsigned long long uhd = 4096ull + 3ull * (4096ull + 3840ull * 2160ull * 16ull);
    unsigned long long sizes[] = {4ull << 20, uhd};
    int fail = 0;
    for (auto b : sizes) {
        printf("size %llu bytes:\n", b);
        fail |= probe(b);
    }
    printf(fail ? "RESULT: FAIL\n" : "RESULT: PASS\n");
    return fail;
}
