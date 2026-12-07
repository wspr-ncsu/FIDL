#!/usr/bin/env bash

set -euo pipefail

CRASH_ROOT="/data/git/differential_harness/harness_automation/crashes_protobuf"

# Cache asn1tools compile result per spec file (not per type) - only check each spec once
declare -A SPEC_COMPILE_OK

for type_dir in "${CRASH_ROOT}"/*/; do
  if [ ! -d "$type_dir" ]; then
    continue
  fi

  dir_name="$(basename "$type_dir")"
  output_file="${type_dir%/}/output.txt"
  if [ -f "$output_file" ]; then
    echo "--------------------------------------------------"
    echo "Skipping ${dir_name} (output.txt already exists)"
    continue
  fi

  echo "--------------------------------------------------"
  echo "Processing crash directory: ${dir_name}"

  TYPE="${dir_name%_*}"
  CODEC="${dir_name##*_}"
  # asn1c binaries use underscores; rasn uses hyphens (e.g. CellToReport_List vs CellToReport-List)
  TYPE_asn1c="${TYPE//-/_}"

  # Optional asn1scc secondary
  ASN1SCC_BIN="/data/git/idl-diff/harness/build/asn1scc_derecode_${TYPE_asn1c}_${CODEC}"
  ASN1SCC_ARGS=()
  if [ -x "$ASN1SCC_BIN" ]; then
    echo "  Found asn1scc binary: ${ASN1SCC_BIN}"
    ASN1SCC_ARGS=(-- "$ASN1SCC_BIN")
  else
    echo "  No asn1scc binary for ${TYPE}/${CODEC}"
  fi

  # Optional python/asn1tools secondary - cache compile result per spec file (not per type)
  ASN1_FILE=""
  PYTHON_ARGS=()

  for spec in /data/git/idl-diff/python/simplified_specs/*.asn1; do
    if [ -f "$spec" ] && grep -Fq "$TYPE" "$spec"; then
      ASN1_FILE="$spec"
      break
    fi
  done

  if [ -n "${ASN1_FILE}" ]; then
    if [[ -v SPEC_COMPILE_OK["$ASN1_FILE"] ]]; then
      spec_ok="${SPEC_COMPILE_OK[$ASN1_FILE]}"
      if [ "${spec_ok}" = "yes" ]; then
        echo "  Reusing cached asn1tools success for spec ${ASN1_FILE##*/}; enabling python secondary"
        PYTHON_ARGS=(-- python /data/git/idl-diff/harness/asn1tools/secondary_asn1tools.py "${ASN1_FILE}" "${CODEC}" "${TYPE}")
      else
        echo "  Reusing cached asn1tools failure for spec ${ASN1_FILE##*/}; skipping python secondary"
      fi
    else
      echo "  Checking asn1tools compatibility for spec: ${ASN1_FILE}"
      if python - <<PY
import sys
try:
    import asn1tools
except ImportError:
    sys.exit(1)
try:
    asn1tools.compile_files("${ASN1_FILE}", codec="${CODEC}", cache_dir="./asn1tools_cache_check")
except Exception:
    sys.exit(1)
PY
      then
        echo "  asn1tools successfully compiled spec; enabling python secondary"
        SPEC_COMPILE_OK["$ASN1_FILE"]="yes"
        PYTHON_ARGS=(-- python /data/git/idl-diff/harness/asn1tools/secondary_asn1tools.py "${ASN1_FILE}" "${CODEC}" "${TYPE}")
      else
        echo "  asn1tools could not compile spec; skipping python secondary (cached for all types in this spec)"
        SPEC_COMPILE_OK["$ASN1_FILE"]="no"
      fi
    fi
  else
    echo "  No ASN.1 spec found mentioning type ${TYPE}; skipping python secondary"
  fi

  echo "  Writing results to: ${output_file}"
  : > "$output_file"

  for file in "${type_dir}"*; do
    if [ -f "$file" ] && [ "$(basename "$file")" != "crash_metadata.csv" ] && [ "$(basename "$file")" != "output.txt" ]; then
      echo "  Running test file: $file"
      {
        echo "==============================="
        echo "Type: $TYPE, Codec: $CODEC"
        echo "Testing: $file"
        cmd=(/data/git/differential_harness/forkserver/target/release/differential_harness
          --test-file "$file"
          --asn1-type "$TYPE"
          --codec "$CODEC"
          --debug
          --
          "/data/git/idl-diff/harness/build/asn1c_derecode_${TYPE_asn1c}_${CODEC}"
          --
          "/data/git/idl-diff/harness/rasn/target/release/rasn_${TYPE}_${CODEC}")

        if [ "${#ASN1SCC_ARGS[@]}" -gt 0 ]; then
          cmd+=("${ASN1SCC_ARGS[@]}")
        fi

        if [ "${#PYTHON_ARGS[@]}" -gt 0 ]; then
          cmd+=("${PYTHON_ARGS[@]}")
        fi

        echo "Command:" "${cmd[@]}"
        if timeout 30 "${cmd[@]}"; then
          echo "Command exited successfully"
        else
          exit_code=$?
          if [ "$exit_code" -eq 124 ]; then
            echo "TIMEOUT: This seed caused a timeout (killed after 30 seconds)"
          else
            echo "Command exited with non-zero status: $exit_code"
          fi
        fi
        echo
      } >> "$output_file" 2>&1
    fi
  done
done

