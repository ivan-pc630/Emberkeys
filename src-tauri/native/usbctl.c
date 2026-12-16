/* Feature report HID tramite richieste di controllo USB (SET_REPORT / GET_REPORT).
   Apre il dispositivo solo per la durata della richiesta: il mouse resta al sistema. */
#include <IOKit/IOKitLib.h>
#include <IOKit/usb/IOUSBLib.h>
#include <IOKit/IOCFPlugIn.h>
#include <CoreFoundation/CoreFoundation.h>

static IOUSBDeviceInterface **find(int vid, int pid) {
    CFMutableDictionaryRef m = IOServiceMatching("IOUSBHostDevice");
    if (!m) return NULL;
    CFNumberRef v = CFNumberCreate(NULL, kCFNumberIntType, &vid);
    CFNumberRef p = CFNumberCreate(NULL, kCFNumberIntType, &pid);
    CFDictionarySetValue(m, CFSTR("idVendor"), v);
    CFDictionarySetValue(m, CFSTR("idProduct"), p);
    CFRelease(v); CFRelease(p);
    io_service_t svc = IOServiceGetMatchingService(kIOMainPortDefault, m); /* consuma m */
    if (!svc) return NULL;
    IOCFPlugInInterface **plug = NULL; SInt32 score = 0;
    kern_return_t kr = IOCreatePlugInInterfaceForService(svc, kIOUSBDeviceUserClientTypeID,
                                                         kIOCFPlugInInterfaceID, &plug, &score);
    IOObjectRelease(svc);
    if (kr != KERN_SUCCESS || !plug) return NULL;
    IOUSBDeviceInterface **dev = NULL;
    (*plug)->QueryInterface(plug, CFUUIDGetUUIDBytes(kIOUSBDeviceInterfaceID), (LPVOID *)&dev);
    IODestroyPlugInInterface(plug);
    return dev;
}

/* read = 1: GET_REPORT, 0: SET_REPORT. buf[0] contiene il report ID.
   Ritorna i byte trasferiti (>= 0), -1 se il dispositivo non c'e, -2 in caso di errore. */
int usb_feature(int vid, int pid, int interface, int read, unsigned char *buf, int len) {
    IOUSBDeviceInterface **dev = find(vid, pid);
    if (!dev) return -1;
    IOUSBDevRequest req;
    req.bmRequestType = read ? 0xA1 : 0x21;
    req.bRequest = read ? 0x01 : 0x09;
    req.wValue = (UInt16)((0x03 << 8) | buf[0]);
    req.wIndex = (UInt16)interface;
    req.wLength = (UInt16)len;
    req.pData = buf;
    req.wLenDone = 0;
    IOReturn e = (*dev)->DeviceRequest(dev, &req);
    (*dev)->Release(dev);
    return e == kIOReturnSuccess ? (int)req.wLenDone : -2;
}
