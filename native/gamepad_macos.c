// Minimal zero-dependency macOS IOKit HID gamepad backend for OP Nova.
// Polls up to 4 connected HID gamepads/joysticks non-blocking on a private
// CFRunLoop mode so it never interferes with the main application event loop.
#include <CoreFoundation/CoreFoundation.h>
#include <IOKit/hid/IOHIDManager.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

enum {
    NOVA_MAX_PADS = 4,
    NOVA_NUM_AXES = 6,
    NOVA_NUM_BUTTONS = 14
};

typedef struct {
    uint8_t connected;
    char name[64];
    float axes[NOVA_NUM_AXES];
    uint8_t buttons[NOVA_NUM_BUTTONS];
} NovaPadSlotC;

typedef struct {
    IOHIDDeviceRef device;
    NovaPadSlotC state;
} NovaPadDev;

typedef struct {
    IOHIDManagerRef manager;
    CFStringRef run_mode;
    NovaPadDev slots[NOVA_MAX_PADS];
} NovaGamepadMac;

static int find_slot(NovaGamepadMac *ctx, IOHIDDeviceRef dev) {
    for (int i = 0; i < NOVA_MAX_PADS; i++) {
        if (ctx->slots[i].device == dev) {
            return i;
        }
    }
    return -1;
}

static void on_device_attach(void *context, IOReturn result, void *sender, IOHIDDeviceRef device) {
    (void)result;
    (void)sender;
    NovaGamepadMac *ctx = (NovaGamepadMac *)context;
    if (!ctx || !device || find_slot(ctx, device) >= 0) {
        return;
    }
    for (int i = 0; i < NOVA_MAX_PADS; i++) {
        if (ctx->slots[i].device == NULL) {
            memset(&ctx->slots[i], 0, sizeof(NovaPadDev));
            ctx->slots[i].device = device;
            ctx->slots[i].state.connected = 1;
            CFTypeRef prod = IOHIDDeviceGetProperty(device, CFSTR(kIOHIDProductKey));
            if (prod && CFGetTypeID(prod) == CFStringGetTypeID()) {
                CFStringGetCString((CFStringRef)prod, ctx->slots[i].state.name,
                                   sizeof(ctx->slots[i].state.name), kCFStringEncodingUTF8);
            }
            if (ctx->slots[i].state.name[0] == '\0') {
                snprintf(ctx->slots[i].state.name, sizeof(ctx->slots[i].state.name),
                         "macOS Gamepad %d", i + 1);
            }
            return;
        }
    }
}

static void on_device_detach(void *context, IOReturn result, void *sender, IOHIDDeviceRef device) {
    (void)result;
    (void)sender;
    NovaGamepadMac *ctx = (NovaGamepadMac *)context;
    if (!ctx || !device) {
        return;
    }
    int idx = find_slot(ctx, device);
    if (idx >= 0) {
        memset(&ctx->slots[idx], 0, sizeof(NovaPadDev));
    }
}

static float normalize_axis(IOHIDElementRef elem, CFIndex raw) {
    CFIndex lo = IOHIDElementGetLogicalMin(elem);
    CFIndex hi = IOHIDElementGetLogicalMax(elem);
    if (hi <= lo) {
        return 0.0f;
    }
    float t = (float)(raw - lo) / (float)(hi - lo);
    return t * 2.0f - 1.0f;
}

static float normalize_trigger(IOHIDElementRef elem, CFIndex raw) {
    CFIndex lo = IOHIDElementGetLogicalMin(elem);
    CFIndex hi = IOHIDElementGetLogicalMax(elem);
    if (hi <= lo) {
        return 0.0f;
    }
    float t = (float)(raw - lo) / (float)(hi - lo);
    return t < 0.0f ? 0.0f : (t > 1.0f ? 1.0f : t);
}

static void on_input_value(void *context, IOReturn result, void *sender, IOHIDValueRef value) {
    (void)result;
    (void)sender;
    NovaGamepadMac *ctx = (NovaGamepadMac *)context;
    if (!ctx || !value) {
        return;
    }
    IOHIDElementRef elem = IOHIDValueGetElement(value);
    if (!elem) {
        return;
    }
    IOHIDDeviceRef dev = IOHIDElementGetDevice(elem);
    int idx = find_slot(ctx, dev);
    if (idx < 0) {
        return;
    }
    NovaPadSlotC *st = &ctx->slots[idx].state;
    uint32_t page = IOHIDElementGetUsagePage(elem);
    uint32_t usage = IOHIDElementGetUsage(elem);
    CFIndex raw = IOHIDValueGetIntegerValue(value);

    if (page == kHIDPage_Button) {
        if (usage >= 1 && usage <= 10) {
            st->buttons[usage - 1] = raw != 0 ? 1 : 0;
        }
    } else if (page == kHIDPage_GenericDesktop) {
        switch (usage) {
            case kHIDUsage_GD_X:
                st->axes[0] = normalize_axis(elem, raw);
                break;
            case kHIDUsage_GD_Y:
                st->axes[1] = normalize_axis(elem, raw);
                break;
            case kHIDUsage_GD_Z:
                st->axes[2] = normalize_axis(elem, raw);
                break;
            case kHIDUsage_GD_Rz:
                st->axes[3] = normalize_axis(elem, raw);
                break;
            case kHIDUsage_GD_Rx:
                st->axes[4] = normalize_trigger(elem, raw);
                break;
            case kHIDUsage_GD_Ry:
                st->axes[5] = normalize_trigger(elem, raw);
                break;
            case kHIDUsage_GD_Hatswitch: {
                CFIndex lo = IOHIDElementGetLogicalMin(elem);
                CFIndex dir = raw - lo;
                st->buttons[10] = (dir == 0 || dir == 1 || dir == 7) ? 1 : 0; // up
                st->buttons[11] = (dir == 3 || dir == 4 || dir == 5) ? 1 : 0; // down
                st->buttons[12] = (dir == 5 || dir == 6 || dir == 7) ? 1 : 0; // left
                st->buttons[13] = (dir == 1 || dir == 2 || dir == 3) ? 1 : 0; // right
                break;
            }
            default:
                break;
        }
    } else if (page == kHIDPage_Simulation) {
        if (usage == kHIDUsage_Sim_Brake) {
            st->axes[4] = normalize_trigger(elem, raw);
        } else if (usage == kHIDUsage_Sim_Accelerator) {
            st->axes[5] = normalize_trigger(elem, raw);
        }
    }
}

static CFDictionaryRef make_match_dict(uint32_t page, uint32_t usage) {
    CFStringRef keys[2] = {CFSTR(kIOHIDDeviceUsagePageKey), CFSTR(kIOHIDDeviceUsageKey)};
    CFNumberRef vals[2];
    vals[0] = CFNumberCreate(kCFAllocatorDefault, kCFNumberSInt32Type, &page);
    vals[1] = CFNumberCreate(kCFAllocatorDefault, kCFNumberSInt32Type, &usage);
    CFDictionaryRef dict = CFDictionaryCreate(
        kCFAllocatorDefault, (const void **)keys, (const void **)vals, 2,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    CFRelease(vals[0]);
    CFRelease(vals[1]);
    return dict;
}

void *nova_gamepad_mac_init(void) {
    NovaGamepadMac *ctx = (NovaGamepadMac *)calloc(1, sizeof(NovaGamepadMac));
    if (!ctx) {
        return NULL;
    }
    ctx->manager = IOHIDManagerCreate(kCFAllocatorDefault, kIOHIDOptionsTypeNone);
    if (!ctx->manager) {
        free(ctx);
        return NULL;
    }
    ctx->run_mode = CFSTR("NovaGamepadHIDMode");

    CFDictionaryRef matches[3];
    matches[0] = make_match_dict(kHIDPage_GenericDesktop, kHIDUsage_GD_GamePad);
    matches[1] = make_match_dict(kHIDPage_GenericDesktop, kHIDUsage_GD_Joystick);
    matches[2] = make_match_dict(kHIDPage_GenericDesktop, kHIDUsage_GD_MultiAxisController);
    CFArrayRef arr = CFArrayCreate(kCFAllocatorDefault, (const void **)matches, 3,
                                   &kCFTypeArrayCallBacks);
    IOHIDManagerSetDeviceMatchingMultiple(ctx->manager, arr);
    CFRelease(arr);
    for (int i = 0; i < 3; i++) {
        CFRelease(matches[i]);
    }

    IOHIDManagerRegisterDeviceMatchingCallback(ctx->manager, on_device_attach, ctx);
    IOHIDManagerRegisterDeviceRemovalCallback(ctx->manager, on_device_detach, ctx);
    IOHIDManagerRegisterInputValueCallback(ctx->manager, on_input_value, ctx);
    IOHIDManagerScheduleWithRunLoop(ctx->manager, CFRunLoopGetCurrent(), ctx->run_mode);

    if (IOHIDManagerOpen(ctx->manager, kIOHIDOptionsTypeNone) != kIOReturnSuccess) {
        IOHIDManagerUnscheduleFromRunLoop(ctx->manager, CFRunLoopGetCurrent(), ctx->run_mode);
        CFRelease(ctx->manager);
        free(ctx);
        return NULL;
    }
    return ctx;
}

void nova_gamepad_mac_poll(void *handle, NovaPadSlotC *out_slots, uint32_t max_slots) {
    NovaGamepadMac *ctx = (NovaGamepadMac *)handle;
    if (!ctx || !out_slots) {
        return;
    }
    // Non-blocking pump on private runloop mode only.
    CFRunLoopRunInMode(ctx->run_mode, 0.0, true);
    uint32_t n = max_slots < NOVA_MAX_PADS ? max_slots : NOVA_MAX_PADS;
    for (uint32_t i = 0; i < n; i++) {
        out_slots[i] = ctx->slots[i].state;
    }
}

void nova_gamepad_mac_destroy(void *handle) {
    NovaGamepadMac *ctx = (NovaGamepadMac *)handle;
    if (!ctx) {
        return;
    }
    if (ctx->manager) {
        IOHIDManagerUnscheduleFromRunLoop(ctx->manager, CFRunLoopGetCurrent(), ctx->run_mode);
        IOHIDManagerClose(ctx->manager, kIOHIDOptionsTypeNone);
        CFRelease(ctx->manager);
        ctx->manager = NULL;
    }
    free(ctx);
}
