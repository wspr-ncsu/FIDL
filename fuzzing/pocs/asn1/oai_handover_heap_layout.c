#include <malloc.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "openair2/COMMON/ngap_messages_types.h"
#include "NGAP_GTPTunnel.h"
#include "NGAP_HandoverCommandTransfer.h"
#include "NGAP_UPTransportLayerInformation.h"
#include "NGAP_TargetNGRANNode-ToSourceNGRANNode-TransparentContainer.h"
#include "uper_decoder.h"
#include "uper_encoder.h"

enum {
  OAI_MESSAGE_HEADER_BYTES = 40,
  OAI_ITTI_PADDING_BYTES = 32,
};

static size_t chunk_size(const void *p)
{
  return ((const size_t *)p)[-1] & ~(size_t)0x7;
}

static unsigned chunk_flags(const void *p)
{
  return ((const size_t *)p)[-1] & 0x7;
}

static void describe(const char *name, const void *p, const void *base)
{
  printf("%-16s %p", name, p);
  if (base)
    printf(" delta=%td", (const unsigned char *)p -
                            (const unsigned char *)base);
  if (p)
    printf(" usable=%zu chunk=%zu flags=%#x",
           malloc_usable_size((void *)p), chunk_size(p), chunk_flags(p));
  putchar('\n');
}

static void *make_encoded_transfer(size_t address_bytes, size_t *encoded_size)
{
  NGAP_HandoverCommandTransfer_t source = {0};
  source.dLForwardingUP_TNLInformation =
      calloc(1, sizeof(*source.dLForwardingUP_TNLInformation));
  source.dLForwardingUP_TNLInformation->present =
      NGAP_UPTransportLayerInformation_PR_gTPTunnel;

  NGAP_GTPTunnel_t *gtp = calloc(1, sizeof(*gtp));
  source.dLForwardingUP_TNLInformation->choice.gTPTunnel = gtp;
  gtp->transportLayerAddress.buf = malloc(address_bytes);
  memset(gtp->transportLayerAddress.buf, 'A', address_bytes);
  gtp->transportLayerAddress.size = address_bytes;
  gtp->gTP_TEID.buf = malloc(4);
  memset(gtp->gTP_TEID.buf, 'T', 4);
  gtp->gTP_TEID.size = 4;

  void *encoded = NULL;
  ssize_t size =
      uper_encode_to_new_buffer(&asn_DEF_NGAP_HandoverCommandTransfer,
                                NULL, &source, &encoded);
  if (size <= 0)
    return NULL;
  *encoded_size = size;
  return encoded;
}

int main(int argc, char **argv)
{
  size_t address_bytes = argc > 1 ? strtoul(argv[1], NULL, 0) : 4096;
  int prime_threshold = argc > 2 ? atoi(argv[2]) : 0;
  size_t pad_size = argc > 3 ? strtoul(argv[3], NULL, 0) : 0;
  size_t allocation_size = OAI_MESSAGE_HEADER_BYTES +
                           OAI_ITTI_PADDING_BYTES +
                           sizeof(ngap_handover_command_t);

  size_t encoded_size = 0;
  void *encoded = make_encoded_transfer(address_bytes, &encoded_size);
  if (!encoded)
    return 1;

  if (prime_threshold) {
    void *prime = calloc(1, allocation_size);
    describe("prime", prime, NULL);
    free(prime);
  }

  void *pad = pad_size ? calloc(1, pad_size) : NULL;
  unsigned char *allocation = calloc(1, allocation_size);
  ngap_handover_command_t *msg =
      (ngap_handover_command_t *)(allocation + OAI_MESSAGE_HEADER_BYTES);
  transport_layer_addr_t *destination =
      &msg->pdu_sessions[NR_MAX_NB_PDU_SESSIONS - 1]
           .ho_command_transfer.gNB_addr;

  NGAP_HandoverCommandTransfer_t *decoded = NULL;
  asn_dec_rval_t rval =
      uper_decode_complete(NULL, &asn_DEF_NGAP_HandoverCommandTransfer,
                           (void **)&decoded, encoded, encoded_size);
  if (rval.code != RC_OK)
    return 1;

  NGAP_UPTransportLayerInformation_t *up =
      decoded->dLForwardingUP_TNLInformation;
  NGAP_GTPTunnel_t *gtp = up->choice.gTPTunnel;

  printf("encoded=%zu requested=%zu destination_offset=%td "
         "bytes_to_requested_end=%td\n",
         encoded_size, allocation_size,
         (unsigned char *)destination->buffer - allocation,
         allocation + allocation_size -
             (unsigned char *)destination->buffer);
  describe("message", allocation, allocation);
  describe("pad", pad, allocation);
  describe("decoded", decoded, allocation);
  describe("up_tnl", up, allocation);
  describe("gtp", gtp, allocation);
  describe("address_buf", gtp->transportLayerAddress.buf, allocation);
  describe("teid_buf", gtp->gTP_TEID.buf, allocation);

  printf("sizeof decoded=%zu up=%zu gtp=%zu\n",
         sizeof(*decoded), sizeof(*up), sizeof(*gtp));
  printf("sizeof target_container=%zu rrc.buf=%zu rrc.size=%zu ext=%zu "
         "target.ctx=%zu\n",
         sizeof(NGAP_TargetNGRANNode_ToSourceNGRANNode_TransparentContainer_t),
         offsetof(NGAP_TargetNGRANNode_ToSourceNGRANNode_TransparentContainer_t,
                  rRCContainer.buf),
         offsetof(NGAP_TargetNGRANNode_ToSourceNGRANNode_TransparentContainer_t,
                  rRCContainer.size),
         offsetof(NGAP_TargetNGRANNode_ToSourceNGRANNode_TransparentContainer_t,
                  iE_Extensions),
         offsetof(NGAP_TargetNGRANNode_ToSourceNGRANNode_TransparentContainer_t,
                  _asn_ctx));
  return 0;
}
