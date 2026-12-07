TYPE="QosFlowPerTNLInformation"
TYPE_asn1c="QosFlowPerTNLInformation"
CODEC="uper"
ASN1_FILE="/data/git/idl-diff/python/simplified_specs/Group3Representative.asn1"
#

#TYPE="UESecurityCapabilities"
#CODEC="uper"

for file in /data/git/differential_harness/harness_automation/crashes_with_all_mutators_march4th/${TYPE}_${CODEC}/*; do
  if [ -f "$file" ]; then
    echo "Testing: $file"
    /data/git/differential_harness/forkserver/target/release/differential_harness \
      --test-file "$file" \
      --asn1-type "$TYPE" \
      --codec "$CODEC" \
      --debug \
      -- \
      /data/git/idl-diff/harness/build/asn1c_derecode_${TYPE_asn1c}_${CODEC} \
      -- \
      /data/git/idl-diff/harness/rasn/target/release/rasn_${TYPE}_${CODEC}
  fi
done
  #    -- \
  #    /data/git/idl-diff/harness/build/asn1scc_derecode_${TYPE_asn1c}_${CODEC}
  #    -- \
  #    python /data/git/idl-diff/harness/asn1tools/secondary_asn1tools.py ${ASN1_FILE} ${CODEC} ${TYPE}
