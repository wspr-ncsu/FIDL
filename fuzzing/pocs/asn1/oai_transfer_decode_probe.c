#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "NGAP_HandoverCommandTransfer.h"
#include "uper_decoder.h"

static int nibble(char c)
{
  if (c >= '0' && c <= '9')
    return c - '0';
  if (c >= 'a' && c <= 'f')
    return c - 'a' + 10;
  if (c >= 'A' && c <= 'F')
    return c - 'A' + 10;
  return -1;
}

int main(int argc, char **argv)
{
  if (argc != 2 || (strlen(argv[1]) & 1) != 0)
    return 2;

  size_t size = strlen(argv[1]) / 2;
  unsigned char *buffer = calloc(size ? size : 1, 1);
  if (!buffer)
    return 2;
  for (size_t i = 0; i < size; ++i) {
    int high = nibble(argv[1][i * 2]);
    int low = nibble(argv[1][i * 2 + 1]);
    if (high < 0 || low < 0)
      return 2;
    buffer[i] = (unsigned char)((high << 4) | low);
  }

  NGAP_HandoverCommandTransfer_t *transfer = NULL;
  asn_dec_rval_t result =
      uper_decode_complete(NULL, &asn_DEF_NGAP_HandoverCommandTransfer,
                           (void **)&transfer, buffer, size);
  printf("code=%d consumed=%zu root=%p dl=%p\n",
         result.code, result.consumed, (void *)transfer,
         transfer
             ? (void *)transfer->dLForwardingUP_TNLInformation
             : NULL);
  free(buffer);
  return 0;
}
