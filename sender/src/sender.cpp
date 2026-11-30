// The ScopeCreep Sender: an OFX plugin for DaVinci Resolve (Linux and Windows on CUDA, macOS on Metal) that passes the
// picture through untouched and hands each frame Resolve renders to the scopecreep app through the Feed.
//
// What it does, in order of importance (ADR 0003: Resolve never waits for scopecreep):
//  - with no app attached it does nothing: it tells Resolve the effect is an identity, so Resolve does not even
//    call render; if Resolve renders anyway, the picture is passed through and nothing else happens;
//  - thumbnail renders (Resolve flags them) are never fed;
//  - the Colour Setup can be set by hand on the node (ADR 0006): it wins over the project's, which the app reads by
//    script, and travels with every frame (Feed protocol 1.1);
//  - every other render on Resolve's GPU path (CUDA, or Metal on a Mac: whichever this build's platform gives
//    Resolve) starts an asynchronous copy into the Feed and returns (feed_core.cpp, feed_cuda.cpp, feed_metal.mm).
//    Background cache renders and repeat renders cannot be told apart here (Resolve does not
//    flag them and a plugin cannot see the playhead), so frames are tagged with the frame number, the timeline
//    rate, the time of the render call and the instance, and the app decides (app/src/viewer_gate.rs).
//
// Raw C OFX API, no support library and no other dependency: the Sender must stay small, and must never link
// OpenEXR, Imath or anything else Resolve bundles its own copy of (ADR 0002).
#include "ofxCore.h"
#include "ofxImageEffect.h"
#include "ofxImageEffectExt.h"
#include "ofxGPURender.h"
#include "ofxParam.h"
#include "ofxProperty.h"

#include "feed_copy.h"
#include "platform.h"
#include "scopecreep_feed.h"
#include "sender_log.h"

#include <algorithm>
#include <atomic>
#include <cstddef>
#include <cstdio>
#include <cstring>
#include <initializer_list>
#include <iterator>
#include <string>

#ifdef SCOPECREEP_METAL
#define SCOPECREEP_GPU_UNSUPPORTED_TEXT \
    "Resolve is not rendering this effect with Metal, so no frames can be sent. Set GPU processing mode to Metal in Resolve's preferences."
#else
#define SCOPECREEP_GPU_UNSUPPORTED_TEXT \
    "Resolve is not rendering this effect with CUDA, so no frames can be sent. Set GPU processing mode to CUDA in Resolve's preferences."
#endif

#define SENDER_ID "com.scopecreep.sender"
#define SENDER_LABEL "ScopeCreep"
#define SENDER_GROUP "ScopeCreep"

namespace {

OfxHost* gHost = nullptr;
OfxPropertySuiteV1* gProp = nullptr;
OfxImageEffectSuiteV1* gEffect = nullptr;
OfxParameterSuiteV1* gParam = nullptr;  // optional: without it there is no manual override
std::atomic<uint32_t> gInstances{0};

// ------------------------------------------------------------- the manual Colour Setup
//
// Choice values are Resolve's own names, written into the Feed as they are. Resolve saves a choice as its index,
// so options may only ever be appended, never reordered or removed.
const char* const kTimelineSpaces[] = {"DaVinci WG/Intermediate", "ACEScct", "ACEScc", "Rec.709 Gamma 2.4", "Rec.2020 Gamma 2.4"};
const char* const kOutputSpaces[] = {"Rec.709 Gamma 2.4", "P3-D65", "Rec.2100 ST2084", "Rec.2100 HLG", "Rec.2020 Gamma 2.4", "sRGB",
                                     "P3-DCI", "Rec.709 BT.1886", "Rec.2100 ST2084 (1000 nit)"};
const char* const kLevels[] = {"Video", "Full"};
const char* const kLevelsFeed[] = {"video", "full"};
struct AcesVersion { const char* label; const char* feedText; };  // the label Resolve shows, the text sent in the Feed
const AcesVersion kAcesVersions[] = {{"ACES 2.0", "2.0"}, {"ACES 1.3", "1.3"}};
#define PARAM_GROUP "colourSetup"
#define PARAM_MANUAL "colourSetupManual"
#define PARAM_TIMELINE "timelineColourSpace"
#define PARAM_OUTPUT "outputColourSpace"
#define PARAM_LEVELS "levels"
#define PARAM_ACES "acesVersion"

template <size_t N>
const char* pick(const char* const (&options)[N], int i)
{
    return options[i >= 0 && (size_t)i < N ? i : 0];
}

template <typename T, size_t N>
size_t paramIndex(const T (&options)[N], int i)
{
    return i >= 0 && (size_t)i < N ? (size_t)i : 0;
}

int paramInt(OfxParamHandle h)
{
    int v = 0;
    if (gParam && h) gParam->paramGetValue(h, &v);
    return v;
}

// What identifies a Sender instance. Resolve reports no project, timeline or page to a plugin (Stage 0), so
// this is all there is: an ordinal within this Resolve process, and the timeline frame rate.
struct Instance {
    uint32_t id = 0;
    double frameRate = 0;
    OfxParamHandle manual = nullptr, timeline = nullptr, output = nullptr, levels = nullptr, aces = nullptr;
};

// The manual controls can be edited only while "Set Colour Setup manually" is on; otherwise they are greyed out,
// so the node never offers settings that are not in effect. Never called from render.
void enableManualControls(const Instance* inst)
{
    if (!gParam) return;
    const int on = paramInt(inst->manual) ? 1 : 0;
    for (OfxParamHandle h : {inst->timeline, inst->output, inst->levels, inst->aces}) {
        OfxPropertySetHandle p = nullptr;
        if (h && gParam->paramGetPropertySet(h, &p) == kOfxStatOK && p) gProp->propSetInt(p, kOfxParamPropEnabled, 0, on);
    }
}


// The manual Colour Setup as Feed protocol 1.1 text into `buf`; returns its length, or 0 when switched off.
size_t manualColourSetup(const Instance* inst, char* buf, size_t cap)
{
    if (!paramInt(inst->manual)) return 0;
    const char* timeline = pick(kTimelineSpaces, paramInt(inst->timeline));
    int n = std::snprintf(buf, cap, "timeline=%s\noutput=%s\nlevels=%s\n", timeline, pick(kOutputSpaces, paramInt(inst->output)),
                          pick(kLevelsFeed, paramInt(inst->levels)));
    if (n > 0 && !std::strncmp(timeline, "ACES", 4) && (size_t)n < cap)
        n += std::snprintf(buf + n, cap - (size_t)n, "aces_version=%s\n", kAcesVersions[paramIndex(kAcesVersions, paramInt(inst->aces))].feedText);
    return n > 0 && (size_t)n < cap ? (size_t)n : 0;
}

Instance* instanceOf(OfxImageEffectHandle effect)
{
    OfxPropertySetHandle props = nullptr;
    void* data = nullptr;
    if (gEffect->getPropertySet(effect, &props) == kOfxStatOK) gProp->propGetPointer(props, kOfxPropInstanceData, 0, &data);
    return (Instance*)data;
}

std::string hostString(const char* prop)
{
    char* value = nullptr;
    if (gProp->propGetString(gHost->host, prop, 0, &value) != kOfxStatOK || !value) return std::string();
    return value;
}

// The host's own version numbers (Resolve: 21,2,0,6), as many as it gives, up to four.
int hostVersion(const char* prop, int (&numbers)[4])
{
    int count = 0;
    while (count < 4 && gProp->propGetInt(gHost->host, prop, count, &numbers[count]) == kOfxStatOK) ++count;
    return count;
}

std::string hostName()
{
    const std::string name = hostString(kOfxPropName), label = hostString(kOfxPropVersionLabel);
    std::string s = name.empty() ? "unknown host" : name;
    if (!label.empty()) s += " " + label;
    return s;
}

// The `host` line of the Sender's log: the host's name, the Resolve version and the OFX API version.
std::string hostLogLine()
{
    int version[4] = {0, 0, 0, 0}, api[4] = {0, 0, 0, 0};
    const int versionCount = hostVersion(kOfxPropVersion, version), apiCount = hostVersion(kOfxPropAPIVersion, api);
    std::string apiText;
    for (int i = 0; i < apiCount; ++i) apiText += (i ? "." : "") + std::to_string(api[i]);
    return scopecreep::sender_log::hostSummary(hostString(kOfxPropName), hostString(kOfxPropVersionLabel), version, versionCount, apiText);
}

struct Image {
    OfxPropertySetHandle props = nullptr;
    void* data = nullptr;
    int bounds[4] = {0, 0, 0, 0};
    int rowBytes = 0;
    bool floatRgba = false;

    bool fetch(OfxImageClipHandle clip, double time)
    {
        if (gEffect->clipGetImage(clip, time, nullptr, &props) != kOfxStatOK || !props) { props = nullptr; return false; }
        gProp->propGetPointer(props, kOfxImagePropData, 0, &data);
        for (int i = 0; i < 4; ++i) gProp->propGetInt(props, kOfxImagePropBounds, i, &bounds[i]);
        gProp->propGetInt(props, kOfxImagePropRowBytes, 0, &rowBytes);
        char* depth = nullptr;
        char* components = nullptr;
        gProp->propGetString(props, kOfxImageEffectPropPixelDepth, 0, &depth);
        gProp->propGetString(props, kOfxImageEffectPropComponents, 0, &components);
        floatRgba = depth && components && !std::strcmp(depth, kOfxBitDepthFloat) && !std::strcmp(components, kOfxImageComponentRGBA);
        return data != nullptr;
    }
    // Byte offset of pixel (x, y) from the start of the image. Rows are stored bottom first; rowBytes may be negative.
    ptrdiff_t offset(int x, int y) const { return (ptrdiff_t)(y - bounds[1]) * rowBytes + (ptrdiff_t)(x - bounds[0]) * 16; }
    // Address of pixel (x, y). Only for host memory: on Metal `data` is an object, not an address.
    char* at(int x, int y) const { return (char*)data + offset(x, y); }
    ~Image()
    {
        if (props) gEffect->clipReleaseImage(props);
    }
};

// ------------------------------------------------------------------ actions

OfxStatus describe(OfxImageEffectHandle effect, const char* label)
{
    OfxPropertySetHandle p = nullptr;
    gEffect->getPropertySet(effect, &p);
    gProp->propSetString(p, kOfxPropLabel, 0, label);
    gProp->propSetString(p, kOfxImageEffectPluginPropGrouping, 0, SENDER_GROUP);
    gProp->propSetString(p, kOfxPropPluginDescription, 0,
                         "Sends the picture to the scopecreep app. Put it on the last timeline node. The picture passes through unchanged.");
    gProp->propSetString(p, kOfxImageEffectPropSupportedContexts, 0, kOfxImageEffectContextFilter);
    gProp->propSetString(p, kOfxImageEffectPropSupportedContexts, 1, kOfxImageEffectContextGeneral);
    gProp->propSetString(p, kOfxImageEffectPropSupportedPixelDepths, 0, kOfxBitDepthFloat);
    gProp->propSetInt(p, kOfxImageEffectPropSupportsMultipleClipDepths, 0, 0);
    gProp->propSetInt(p, kOfxImageEffectPropSupportsTiles, 0, 0);
    gProp->propSetInt(p, kOfxImageEffectPropSupportsMultiResolution, 0, 0);
    gProp->propSetString(p, kOfxImageEffectPluginRenderThreadSafety, 0, kOfxImageEffectRenderFullySafe);
#ifdef SCOPECREEP_METAL
    // Resolve's Metal render path: frames arrive as MTLBuffers, so Resolve does not copy them to host memory
    // itself (and the CPU could not read them anyway: they are private to the GPU).
    gProp->propSetString(p, kOfxImageEffectPropMetalRenderSupported, 0, "true");
#else
    // Resolve's CUDA render path: frames arrive as GPU pointers, so Resolve does not copy them to host memory
    // itself (that copy slowed UHD playback at 50 and 60 fps to about 30 fps in Stage 0).
    gProp->propSetString(p, kOfxImageEffectPropCudaRenderSupported, 0, "true");
    gProp->propSetString(p, kOfxImageEffectPropCudaStreamSupported, 0, "true");
#endif
    return kOfxStatOK;
}

template <size_t N>
void defineChoice(OfxParamSetHandle ps, const char* name, const char* label, const char* hint, const char* const (&options)[N])
{
    OfxPropertySetHandle p = nullptr;
    if (gParam->paramDefine(ps, kOfxParamTypeChoice, name, &p) != kOfxStatOK || !p) return;
    gProp->propSetString(p, kOfxPropLabel, 0, label);
    gProp->propSetString(p, kOfxParamPropHint, 0, hint);
    gProp->propSetString(p, kOfxParamPropParent, 0, PARAM_GROUP);
    gProp->propSetInt(p, kOfxParamPropAnimates, 0, 0);
    gProp->propSetInt(p, kOfxParamPropDefault, 0, 0);
    for (size_t i = 0; i < N; ++i) gProp->propSetString(p, kOfxParamPropChoiceOption, (int)i, options[i]);
}

// The manual override: for Resolve's free version (no scripting), or to say what the project cannot (ACES 1.3).
void defineColourSetupParams(OfxImageEffectHandle effect)
{
    OfxParamSetHandle ps = nullptr;
    if (!gParam || gEffect->getParamSet(effect, &ps) != kOfxStatOK || !ps) return;
    OfxPropertySetHandle p = nullptr;
    if (gParam->paramDefine(ps, kOfxParamTypeGroup, PARAM_GROUP, &p) == kOfxStatOK && p) gProp->propSetString(p, kOfxPropLabel, 0, "Colour Setup");
    if (gParam->paramDefine(ps, kOfxParamTypeBoolean, PARAM_MANUAL, &p) == kOfxStatOK && p) {
        gProp->propSetString(p, kOfxPropLabel, 0, "Set Colour Setup manually");
        gProp->propSetString(p, kOfxParamPropHint, 0,
                             "Off: scopecreep reads the Colour Setup from the project (Resolve Studio, external scripting set to Local). "
                             "On: these settings are used instead.");
        gProp->propSetString(p, kOfxParamPropParent, 0, PARAM_GROUP);
        gProp->propSetInt(p, kOfxParamPropAnimates, 0, 0);
        gProp->propSetInt(p, kOfxParamPropDefault, 0, 0);
    }
    defineChoice(ps, PARAM_TIMELINE, "Timeline Colour Space", "The colour space the project grades in.", kTimelineSpaces);
    defineChoice(ps, PARAM_OUTPUT, "Output Colour Space", "What Resolve delivers to the monitor. For ACES, the output transform.", kOutputSpaces);
    defineChoice(ps, PARAM_LEVELS, "Levels", "Video (legal range) or Full (data levels), as set in Resolve.", kLevels);
    {
        const char* labels[std::size(kAcesVersions)];
        for (size_t i = 0; i < std::size(kAcesVersions); ++i) labels[i] = kAcesVersions[i].label;
        defineChoice(ps, PARAM_ACES, "ACES version", "Only used with an ACES timeline. Resolve does not tell scripts which ACES version a project uses.", labels);
    }
}

OfxStatus describeInContext(OfxImageEffectHandle effect)
{
    defineColourSetupParams(effect);
    for (const char* name : {kOfxImageEffectSimpleSourceClipName, kOfxImageEffectOutputClipName}) {
        OfxPropertySetHandle clip = nullptr;
        gEffect->clipDefine(effect, name, &clip);
        gProp->propSetString(clip, kOfxImageEffectPropSupportedComponents, 0, kOfxImageComponentRGBA);
        gProp->propSetInt(clip, kOfxImageEffectPropSupportsTiles, 0, 0);
    }
    return kOfxStatOK;
}

OfxStatus createInstance(OfxImageEffectHandle effect)
{
    scopecreep::feedOpen(hostName().c_str());
    Instance* inst = new Instance();
    inst->id = gInstances.fetch_add(1) + 1;
    OfxPropertySetHandle props = nullptr;
    gEffect->getPropertySet(effect, &props);
    gProp->propGetDouble(props, kOfxImageEffectPropFrameRate, 0, &inst->frameRate);
    OfxParamSetHandle ps = nullptr;
    if (gParam && gEffect->getParamSet(effect, &ps) == kOfxStatOK && ps) {
        gParam->paramGetHandle(ps, PARAM_MANUAL, &inst->manual, nullptr);
        gParam->paramGetHandle(ps, PARAM_TIMELINE, &inst->timeline, nullptr);
        gParam->paramGetHandle(ps, PARAM_OUTPUT, &inst->output, nullptr);
        gParam->paramGetHandle(ps, PARAM_LEVELS, &inst->levels, nullptr);
        gParam->paramGetHandle(ps, PARAM_ACES, &inst->aces, nullptr);
    }
    gProp->propSetPointer(props, kOfxPropInstanceData, 0, inst);
    enableManualControls(inst);
    scopecreep::feedRegister(inst->id, inst->frameRate);
    scopecreep::sender_log::write(scopecreep::sender_log::Level::Info, "instance %u created, timeline rate %g", inst->id, inst->frameRate);
    return kOfxStatOK;
}

OfxStatus destroyInstance(OfxImageEffectHandle effect)
{
    if (Instance* inst = instanceOf(effect)) {
        scopecreep::feedUnregister(inst->id);
        scopecreep::sender_log::write(scopecreep::sender_log::Level::Info, "instance %u destroyed", inst->id);
    }
    delete instanceOf(effect);
    return kOfxStatOK;
}

// The user changed a parameter: when it is the manual switch, grey the manual controls out or let them be edited.
OfxStatus instanceChanged(OfxImageEffectHandle effect, OfxPropertySetHandle inArgs)
{
    char* name = nullptr;
    gProp->propGetString(inArgs, kOfxPropName, 0, &name);
    Instance* inst = instanceOf(effect);
    if (!inst || !name || std::strcmp(name, PARAM_MANUAL)) return kOfxStatReplyDefault;
    enableManualControls(inst);
    return kOfxStatOK;
}

// With no app attached the Sender is an identity: Resolve can skip it altogether.
OfxStatus isIdentity(OfxPropertySetHandle inArgs, OfxPropertySetHandle outArgs)
{
    if (scopecreep::feedReaderPresent()) return kOfxStatReplyDefault;
    double time = 0;
    gProp->propGetDouble(inArgs, kOfxPropTime, 0, &time);
    gProp->propSetString(outArgs, kOfxPropName, 0, kOfxImageEffectSimpleSourceClipName);
    gProp->propSetDouble(outArgs, kOfxPropTime, 0, time);
    return kOfxStatOK;
}

OfxStatus render(OfxImageEffectHandle effect, OfxPropertySetHandle inArgs)
{
    const uint64_t t0 = scfeed_now_ns();
    Instance* inst = instanceOf(effect);
    if (!inst) return kOfxStatFailed;

    double time = 0;
    gProp->propGetDouble(inArgs, kOfxPropTime, 0, &time);
    int win[4] = {0, 0, 0, 0};
    for (int i = 0; i < 4; ++i) gProp->propGetInt(inArgs, kOfxImageEffectPropRenderWindow, i, &win[i]);
    // Which GPU API Resolve is rendering this call on: what it offers, not what the Sender would like.
    int gpuEnabled = 0;
    void* stream = nullptr;  // CUDA: Resolve's stream. Metal: Resolve's command queue.
#ifdef SCOPECREEP_METAL
    gProp->propGetInt(inArgs, kOfxImageEffectPropMetalEnabled, 0, &gpuEnabled);
    if (gpuEnabled) gProp->propGetPointer(inArgs, kOfxImageEffectPropMetalCommandQueue, 0, &stream);
    if (!stream) gpuEnabled = 0;
#else
    gProp->propGetInt(inArgs, kOfxImageEffectPropCudaEnabled, 0, &gpuEnabled);
    if (gpuEnabled) gProp->propGetPointer(inArgs, kOfxImageEffectPropCudaStream, 0, &stream);
#endif

    OfxImageClipHandle srcClip = nullptr, dstClip = nullptr;
    OfxPropertySetHandle srcClipProps = nullptr, dstClipProps = nullptr;
    gEffect->clipGetHandle(effect, kOfxImageEffectSimpleSourceClipName, &srcClip, &srcClipProps);
    gEffect->clipGetHandle(effect, kOfxImageEffectOutputClipName, &dstClip, &dstClipProps);
    Image src, dst;
    if (!src.fetch(srcClip, time) || !dst.fetch(dstClip, time)) return kOfxStatFailed;

    // The part of the render window both images cover.
    const int x1 = std::max(win[0], std::max(src.bounds[0], dst.bounds[0])), x2 = std::min(win[2], std::min(src.bounds[2], dst.bounds[2]));
    const int y1 = std::max(win[1], std::max(src.bounds[1], dst.bounds[1])), y2 = std::min(win[3], std::min(src.bounds[3], dst.bounds[3]));
    const int width = x2 - x1, height = y2 - y1;
    if (!src.floatRgba || !dst.floatRgba || width <= 0 || height <= 0) return kOfxStatFailed;

    int thumbnail = 0;
    gProp->propGetInt(srcClipProps, kOfxImageClipPropThumbnail, 0, &thumbnail);
    // Every other render is recorded against this instance in the Feed's registry, fed or not: it is how the
    // app tells which Senders are active (feed/PROTOCOL.md, "More than one Sender").
    if (!thumbnail) scopecreep::feedNoteRender(inst->id, time, t0);

    scopecreep::Render what = scopecreep::Render::Idle;
    if (gpuEnabled) {
#ifdef SCOPECREEP_METAL
        // Resolve's images are MTLBuffers with private storage; the pixel (x1, y1) is `offset` bytes into one.
        if (src.rowBytes <= 0 || dst.rowBytes <= 0) return kOfxStatFailed;  // bottom-up images have no blit; Resolve does not send them
        if (!scopecreep::metalPassthrough(stream, dst.data, (size_t)dst.offset(x1, y1), (size_t)dst.rowBytes, src.data, (size_t)src.offset(x1, y1),
                                          (size_t)src.rowBytes, (size_t)width * 16, (size_t)height))
            return kOfxStatFailed;
#else
        if (!scopecreep::cudaPassthrough(stream, dst.at(x1, y1), (size_t)dst.rowBytes, src.at(x1, y1), (size_t)src.rowBytes, (size_t)width * 16, (size_t)height))
            return kOfxStatFailed;
#endif
        if (thumbnail) {
            what = scopecreep::Render::Thumbnail;
        } else if (scopecreep::feedReaderPresent() && !scopecreep::feedIsGuest()) {
            scopecreep::FrameInfo info;
            info.width = width;
            info.height = height;
            info.frameTime = time;
            info.frameRate = inst->frameRate;
            info.instance = inst->id;
            info.renderNs = t0;
            char colour[512];
            info.colourSetupBytes = manualColourSetup(inst, colour, sizeof colour);
            info.colourSetup = colour;
            info.colourProvenance = info.colourSetupBytes ? SCFEED_PROVENANCE_MANUAL : SCFEED_PROVENANCE_NONE;
#ifdef SCOPECREEP_METAL
            scopecreep::feedSubmitMetal(stream, src.data, (size_t)src.offset(x1, y1), (size_t)src.rowBytes, info);
#else
            scopecreep::feedSubmitCuda(stream, src.at(x1, y1), (size_t)src.rowBytes, info);
#endif
            what = scopecreep::Render::Fed;
        }
    } else {
        // Resolve is rendering on the CPU or another GPU API than this build's. Pass the picture through; frames
        // are not fed: copying them from here would make Resolve wait.
        for (int y = y1; y < y2; ++y) std::memcpy(dst.at(x1, y), src.at(x1, y), (size_t)width * 16);
        if (thumbnail) {
            what = scopecreep::Render::Thumbnail;
        } else if (scopecreep::feedReaderPresent() && !scopecreep::feedIsGuest()) {
            what = scopecreep::Render::Unsupported;
            scopecreep::feedSetError(SCOPECREEP_GPU_UNSUPPORTED_TEXT);
        }
    }
    scopecreep::feedCount(what, t0, scfeed_now_ns() - t0);
    return kOfxStatOK;
}

OfxStatus mainEntry(const char* action, const void* handle, OfxPropertySetHandle inArgs, OfxPropertySetHandle outArgs, const char* label)
{
    OfxImageEffectHandle effect = (OfxImageEffectHandle)handle;
    if (!std::strcmp(action, kOfxImageEffectActionRender)) return render(effect, inArgs);
    if (!std::strcmp(action, kOfxImageEffectActionIsIdentity)) return isIdentity(inArgs, outArgs);
    if (!std::strcmp(action, kOfxActionLoad)) {
        if (!gProp || !gEffect) return kOfxStatErrMissingHostFeature;
        using scopecreep::sender_log::Level;
#ifdef SCOPECREEP_METAL
        scopecreep::sender_log::write(Level::Info, "loaded Sender %s gpu=Metal", SCOPECREEP_SENDER_VERSION);
        scopecreep::logMetalSetup();
#else
        scopecreep::sender_log::write(Level::Info, "loaded Sender %s gpu=CUDA", SCOPECREEP_SENDER_VERSION);
        scopecreep::logCudaSetup();
#endif
        scopecreep::sender_log::write(Level::Info, "%s", hostLogLine().c_str());
        scopecreep::feedOpen(hostName().c_str());
        return kOfxStatOK;
    }
    if (!std::strcmp(action, kOfxActionDescribe)) return describe(effect, label);
    if (!std::strcmp(action, kOfxImageEffectActionDescribeInContext)) return describeInContext(effect);
    if (!std::strcmp(action, kOfxActionCreateInstance)) return createInstance(effect);
    if (!std::strcmp(action, kOfxActionDestroyInstance)) return destroyInstance(effect);
    if (!std::strcmp(action, kOfxActionInstanceChanged)) return instanceChanged(effect, inArgs);
    return kOfxStatReplyDefault;
}

void setHost(OfxHost* host)
{
    gHost = host;
    if (!host) return;
    gProp = (OfxPropertySuiteV1*)host->fetchSuite(host->host, kOfxPropertySuite, 1);
    gEffect = (OfxImageEffectSuiteV1*)host->fetchSuite(host->host, kOfxImageEffectSuite, 1);
    gParam = (OfxParameterSuiteV1*)host->fetchSuite(host->host, kOfxParameterSuite, 1);
}

OfxStatus senderEntry(const char* action, const void* handle, OfxPropertySetHandle inArgs, OfxPropertySetHandle outArgs)
{
    return mainEntry(action, handle, inArgs, outArgs, SENDER_LABEL);
}
OfxPlugin gSender = {kOfxImageEffectPluginApi, 1, SENDER_ID, 0, 1, setHost, senderEntry};

}  // namespace

extern "C" {
SENDER_EXPORT int OfxGetNumberOfPlugins(void)
{
    return 1;
}
SENDER_EXPORT OfxPlugin* OfxGetPlugin(int nth)
{
    if (nth == 0) return &gSender;
    return nullptr;
}
}
