#include "hxusb.h"
#include <string.h>
#include <IOKit/IOKitLib.h>
#include <IOKit/usb/IOUSBLib.h>
#include <IOKit/IOCFPlugIn.h>
#include <CoreFoundation/CoreFoundation.h>

static IOUSBDeviceInterface **dev = NULL;
static int cur_vid = 0, cur_pid = 0;

void hx_close(void) {
    if (dev) { (*dev)->Release(dev); dev = NULL; }
    cur_vid = 0; cur_pid = 0;
}

int hx_open(int vid, int pid) {
    if (dev && cur_vid == vid && cur_pid == pid) return 1;
    hx_close();
    CFMutableDictionaryRef m = IOServiceMatching("IOUSBHostDevice");
    CFNumberRef v = CFNumberCreate(NULL, kCFNumberIntType, &vid);
    CFNumberRef p = CFNumberCreate(NULL, kCFNumberIntType, &pid);
    CFDictionarySetValue(m, CFSTR("idVendor"), v);
    CFDictionarySetValue(m, CFSTR("idProduct"), p);
    CFRelease(v); CFRelease(p);
    io_service_t svc = IOServiceGetMatchingService(kIOMainPortDefault, m);
    if (!svc) return 0;
    IOCFPlugInInterface **plug = NULL; SInt32 score = 0;
    kern_return_t kr = IOCreatePlugInInterfaceForService(svc, kIOUSBDeviceUserClientTypeID,
                                                         kIOCFPlugInInterfaceID, &plug, &score);
    IOObjectRelease(svc);
    if (kr != KERN_SUCCESS || !plug) return 0;
    (*plug)->QueryInterface(plug, CFUUIDGetUUIDBytes(kIOUSBDeviceInterfaceID), (LPVOID *)&dev);
    IODestroyPlugInInterface(plug);
    if (dev) { cur_vid = vid; cur_pid = pid; }
    return dev ? 1 : 0;
}

static IOReturn set_feature(unsigned char *data) {
    IOUSBDevRequest req;
    req.bmRequestType = 0x21;          /* host -> device, class, interface */
    req.bRequest = 0x09;               /* SET_REPORT */
    req.wValue = (0x03 << 8) | 0x00;   /* feature report, ID 0 */
    req.wIndex = 0;                    /* interfaccia 0 */
    req.wLength = 64;
    req.pData = data;
    return (*dev)->DeviceRequest(dev, &req);
}

int hx_send_frame(const unsigned char *rgb) {
    if (!dev) return -1;
    unsigned char init[64] = {0};
    init[0] = 0x04; init[1] = 0xF2; init[8] = 0x05;
    IOReturn e = set_feature(init);
    if (e != kIOReturnSuccess) { hx_close(); return (int)e; }
    for (int pk = 0; pk < 5; pk++) {
        unsigned char buf[64] = {0};
        for (int k = 0; k < 16; k++) {
            int led = pk * 16 + k;
            buf[k * 4] = 0x81;
            if (led < HX_LED_COUNT) {
                buf[k * 4 + 1] = rgb[led * 3];
                buf[k * 4 + 2] = rgb[led * 3 + 1];
                buf[k * 4 + 3] = rgb[led * 3 + 2];
            }
        }
        e = set_feature(buf);
        if (e != kIOReturnSuccess) { hx_close(); return (int)e; }
    }
    return 0;
}
