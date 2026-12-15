// Servizio "tasti Mac sempre attivi": launchd avvia Emberkeys con --apply-keys quando la
// tastiera viene collegata. L'evento va ritirato, altrimenti launchd riavvia il servizio
// di continuo: qui lo si ritira e basta (le rimappature le applica il codice Rust).
#include <xpc/xpc.h>
#include <dispatch/dispatch.h>

void ek_listen_events(void) {
    xpc_set_event_stream_handler("com.apple.iokit.matching",
                                 dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT, 0),
                                 ^(xpc_object_t event) { (void)event; });
}
