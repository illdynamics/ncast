#ifndef NCAST_CORE_H
#define NCAST_CORE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

char *ncast_ios_device_fingerprint(const char *data_dir);
char *ncast_ios_generate_pairing_token(const char *data_dir, const char *host, uint16_t port);
char *ncast_ios_parse_pairing_token(const char *token);
void ncast_ios_free_string(char *value);

#ifdef __cplusplus
}
#endif

#endif
