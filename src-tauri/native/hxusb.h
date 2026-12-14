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

/* Un singolo feature report da 64 byte (SET_REPORT) verso l'interfaccia windex.
   Ritorna 0 se ok. Non chiude il collegamento in caso di errore. */
int hx_set_report(const unsigned char *buf64, int windex);

/* Legge un feature report da 64 byte (GET_REPORT) dall'interfaccia windex.
   Ritorna il numero di byte letti (>= 0) oppure un codice di errore negativo. */
int hx_get_report(unsigned char *out64, int windex);

void hx_close(void);

#endif
