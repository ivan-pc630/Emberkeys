#ifndef HXUSB_H
#define HXUSB_H

/* Driver per i LED delle tastiere HyperX Alloy Origins 60.
   Usa richieste di controllo USB (SET_REPORT feature) sull'interfaccia 0,
   cosi funziona anche mentre Karabiner-Elements usa la tastiera. */

#define HX_LED_COUNT 71

/* Apre la tastiera con vendor/product indicati. 1 se pronta, 0 altrimenti.
   Se e gia aperta un'altra tastiera, la chiude prima. */
int hx_open(int vid, int pid);

/* rgb: HX_LED_COUNT * 3 byte (R,G,B per ogni LED, indice 0 inutilizzato).
   Ritorna 0 se ok, altrimenti un codice di errore (e chiude il collegamento). */
int hx_send_frame(const unsigned char *rgb);

void hx_close(void);

#endif
