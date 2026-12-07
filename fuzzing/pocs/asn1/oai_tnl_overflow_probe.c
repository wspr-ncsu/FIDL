#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "common/platform_types.h"
#include "NGAP_GTPTunnel.h"
#include "NGAP_HandoverCommandTransfer.h"
#include "NGAP_UPTransportLayerInformation.h"
#include "aper_decoder.h"
#include "uper_decoder.h"

static int hex_value(char c)
{
  if (c >= '0' && c <= '9')
    return c - '0';
  if (c >= 'a' && c <= 'f')
    return c - 'a' + 10;
  if (c >= 'A' && c <= 'F')
    return c - 'A' + 10;
  return -1;
}

static unsigned char *decode_hex(const char *hex, size_t *size)
{
  if (strlen(hex) & 1)
    return NULL;

  *size = strlen(hex) / 2;
  unsigned char *buf = malloc(*size);
  if (!buf)
    return NULL;

  for (size_t i = 0; i < *size; ++i) {
    int high = hex_value(hex[2 * i]);
    int low = hex_value(hex[2 * i + 1]);
    if (high < 0 || low < 0) {
      free(buf);
      return NULL;
    }
    buf[i] = (unsigned char)((high << 4) | low);
  }
  return buf;
}

/*
 * This isolates the source-level copy operation in ngap_common.c. Production
 * allocation and compiler hardening differ by call path; see README.md.
 */
static void oai_copy_transport_address(transport_layer_addr_t *out,
                                       const BIT_STRING_t in)
{
  if (in.size) {
    memcpy(out->buffer, in.buf, in.size);
    out->length = in.size;
  }
}

int main(int argc, char **argv)
{
  if (argc != 3) {
    fprintf(stderr, "usage: %s gtptunnel|handover HEX\n", argv[0]);
    return 2;
  }

  size_t size;
  unsigned char *buf = decode_hex(argv[2], &size);
  if (!buf)
    return 2;

  transport_layer_addr_t out = {0};

  if (strcmp(argv[1], "gtptunnel") == 0) {
    NGAP_GTPTunnel_t *gtp = NULL;
    asn_dec_rval_t rval =
        aper_decode(NULL, &asn_DEF_NGAP_GTPTunnel, (void **)&gtp,
                    buf, size, 0, 0);
    if (rval.code != RC_OK)
      return 1;

    printf("decoded address bytes=%zu, destination bytes=%zu\n",
           gtp->transportLayerAddress.size, sizeof(out.buffer));
    fflush(stdout);
    oai_copy_transport_address(&out, gtp->transportLayerAddress);
    ASN_STRUCT_FREE(asn_DEF_NGAP_GTPTunnel, gtp);
  } else if (strcmp(argv[1], "handover") == 0) {
    NGAP_HandoverCommandTransfer_t *transfer = NULL;
    asn_dec_rval_t rval =
        uper_decode_complete(NULL, &asn_DEF_NGAP_HandoverCommandTransfer,
                             (void **)&transfer, buf, size);
    if (rval.code != RC_OK ||
        !transfer->dLForwardingUP_TNLInformation ||
        transfer->dLForwardingUP_TNLInformation->present !=
            NGAP_UPTransportLayerInformation_PR_gTPTunnel)
      return 1;

    NGAP_GTPTunnel_t *gtp =
        transfer->dLForwardingUP_TNLInformation->choice.gTPTunnel;
    printf("decoded address bytes=%zu, destination bytes=%zu\n",
           gtp->transportLayerAddress.size, sizeof(out.buffer));
    fflush(stdout);
    oai_copy_transport_address(&out, gtp->transportLayerAddress);
    ASN_STRUCT_FREE(asn_DEF_NGAP_HandoverCommandTransfer, transfer);
  } else {
    return 2;
  }

  free(buf);
  return 0;
}
