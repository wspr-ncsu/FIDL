#include <stdio.h>

#include "NGAP_HandoverCommand.h"
#include "NGAP_NGAP-PDU.h"
#include "NGAP_ProtocolIE-Field.h"
#include "NGAP_SuccessfulOutcome.h"

int main(void)
{
  printf("NGAP_NGAP_PDU_t %zu\n", sizeof(NGAP_NGAP_PDU_t));
  printf("NGAP_SuccessfulOutcome_t %zu\n",
         sizeof(NGAP_SuccessfulOutcome_t));
  printf("NGAP_HandoverCommand_t %zu\n",
         sizeof(NGAP_HandoverCommand_t));
  printf("NGAP_HandoverCommandIEs_t %zu\n",
         sizeof(NGAP_HandoverCommandIEs_t));
  return 0;
}
