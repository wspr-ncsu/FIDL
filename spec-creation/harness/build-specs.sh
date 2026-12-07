#!/bin/bash

ASN1_SPEC=$1
OUTPUT_DIR=$2
cwd=$(pwd)
BASENAME=$(basename "$ASN1_SPEC")
BASENAME_NO_EXT="${BASENAME%.*}"

ASN1C_CMD="rm -f $OUTPUT_DIR/asn1c/generated/$BASENAME/*.c $OUTPUT_DIR/asn1c/generated/$BASENAME/*.h && /data/git/mouse07410/asn1c/asn1c/asn1c -findirect-choice -fcompound-names -fincludes-quoted -fno-include-deps -no-gen-example -S /data/git/idl-diff/harness/asn1c/asn1c/skeletons/ -D $OUTPUT_DIR/asn1c/generated/$BASENAME $ASN1_SPEC"
ASN1SCC_CMD="rm -f $OUTPUT_DIR/asn1scc/${BASENAME_NO_EXT}.c $OUTPUT_DIR/asn1scc/${BASENAME_NO_EXT}.h $OUTPUT_DIR/asn1scc/asn1crt_encoding_uper.c $OUTPUT_DIR/asn1scc/asn1crt_encoding_uper.h $OUTPUT_DIR/asn1scc/asn1crt_encoding.c $OUTPUT_DIR/asn1scc/asn1crt_encoding.h $OUTPUT_DIR/asn1scc/asn1crt.c $OUTPUT_DIR/asn1scc/asn1crt.h && cd \$(dirname \"$ASN1_SPEC\") && /data/git/asn1scc/asn1-docker.sh --field-prefix AUTO -c -uPER ${BASENAME} && mv \"${BASENAME_NO_EXT}.c\" \"${BASENAME_NO_EXT}.h\" \"asn1crt_encoding_uper.c\" \"asn1crt_encoding_uper.h\" \"asn1crt_encoding.c\" \"asn1crt_encoding.h\" \"asn1crt.c\" \"asn1crt.h\" \"$OUTPUT_DIR/asn1scc/\""
ESNACC_CMD="rm -f $OUTPUT_DIR/esnaccng/*.c $OUTPUT_DIR/esnaccng/*.h && cd $OUTPUT_DIR/esnaccng && esnacc -c $ASN1_SPEC"
#RASN_CMD="rm -f $OUTPUT_DIR/rasn/src/generated.rs && cd $OUTPUT_DIR/rasn/src && /home/swthorn/.cargo/bin/rasn_compiler_cli --module $ASN1_SPEC"
RASN_CMD="rm -f $OUTPUT_DIR/rasn/src/generated.rs && cd $OUTPUT_DIR/rasn/src && /data/git/original/compiler/target/release/rasn_compiler_cli --module $ASN1_SPEC"
ASN1TOOLS_CMD="cd $OUTPUT_DIR/asn1tools && python /data/git/idl-diff/harness/asn1tools/compile.py $ASN1_SPEC uper"

if [ -z "$ASN1_SPEC" ]; then
    echo "Usage: $0 <ASN.1 specification file>"
    exit 1
fi

if [ ! -f "$ASN1_SPEC" ]; then
    echo "Error: ASN.1 specification file not found: $ASN1_SPEC"
    exit 1
fi

if [ -z "$OUTPUT_DIR" ]; then
    echo "Usage: $0 <ASN.1 specification file> <output directory>"
    exit 1
fi

if [ ! -d "$OUTPUT_DIR" ]; then
    echo "Error: Output directory not found: $OUTPUT_DIR"
    exit 1
fi

mkdir -p $OUTPUT_DIR/asn1c
mkdir -p $OUTPUT_DIR/asn1scc
mkdir -p $OUTPUT_DIR/esnaccng
mkdir -p $OUTPUT_DIR/rasn
mkdir -p $OUTPUT_DIR/asn1tools

# Track command results
RESULTS=()
COMMAND_OUTPUTS=()


# Run ASN1C command
mkdir -p $OUTPUT_DIR/asn1c/generated/$BASENAME
OUTPUT=$(bash -c "$ASN1C_CMD" 2>&1)
if [ $? -eq 0 ]; then
    RESULTS+=("asn1c: SUCCESS")
else
    RESULTS+=("asn1c: FAILED")
    COMMAND_OUTPUTS+=("ASN1C command failed:")
    COMMAND_OUTPUTS+=("Command: $ASN1C_CMD")
    COMMAND_OUTPUTS+=("Output: $OUTPUT")
    COMMAND_OUTPUTS+=("")
	cd $cwd
fi

# Run ASN1SCC command
OUTPUT=$(bash -c "$ASN1SCC_CMD" 2>&1)
if [ $? -eq 0 ]; then
    RESULTS+=("asn1scc: SUCCESS")
else
    RESULTS+=("asn1scc: FAILED")
    COMMAND_OUTPUTS+=("ASN1SCC command failed:")
    COMMAND_OUTPUTS+=("Command: $ASN1SCC_CMD")
    COMMAND_OUTPUTS+=("Output: $OUTPUT")
    COMMAND_OUTPUTS+=("")
	cd $cwd
fi

# Run ESNACC command
OUTPUT=$(bash -c "$ESNACC_CMD" 2>&1)
if [ $? -eq 0 ]; then
    RESULTS+=("esnacc: SUCCESS")
else
    RESULTS+=("esnacc: FAILED")
    COMMAND_OUTPUTS+=("ESNACC command failed:")
    COMMAND_OUTPUTS+=("Command: $ESNACC_CMD")
    COMMAND_OUTPUTS+=("Output: $OUTPUT")
    COMMAND_OUTPUTS+=("")
	cd $cwd
fi

# Run RASN command
OUTPUT=$(bash -c "$RASN_CMD" 2>&1)
if [ $? -eq 0 ]; then
    RESULTS+=("rasn: SUCCESS")
else
    RESULTS+=("rasn: FAILED")
    COMMAND_OUTPUTS+=("RASN command failed:")
    COMMAND_OUTPUTS+=("Command: $RASN_CMD")
    COMMAND_OUTPUTS+=("Output: $OUTPUT")
    COMMAND_OUTPUTS+=("")
	cd $cwd
fi

# Run ASN1TOOLS command
OUTPUT=$(bash -c "$ASN1TOOLS_CMD" 2>&1)
if [ $? -eq 0 ]; then
    RESULTS+=("asn1tools: SUCCESS")
else
    RESULTS+=("asn1tools: FAILED")
    COMMAND_OUTPUTS+=("asn1tools command failed:")
    COMMAND_OUTPUTS+=("Command: $ASN1TOOLS_CMD")
    COMMAND_OUTPUTS+=("Output: $OUTPUT")
    COMMAND_OUTPUTS+=("")
	cd $cwd
fi

source $OUTPUT_DIR/venv/bin/activate

# Extract successful compilers from results
SUCCESSFUL_COMPILERS=()
for result in "${RESULTS[@]}"; do
    if [[ $result == *": SUCCESS" ]]; then
        compiler=$(echo "$result" | cut -d':' -f1)
        # Map compiler names to template_creator.py expected names
        case "$compiler" in
            "esnacc") SUCCESSFUL_COMPILERS+=("esnaccng") ;;
            *) SUCCESSFUL_COMPILERS+=("$compiler") ;;
        esac
    fi
done

# Create comma-separated list for --compilers parameter
COMPILERS_ARG=""
if [ ${#SUCCESSFUL_COMPILERS[@]} -gt 0 ]; then
    COMPILERS_LIST=""
    for compiler in "${SUCCESSFUL_COMPILERS[@]}"; do
        if [ -z "$COMPILERS_LIST" ]; then
            COMPILERS_LIST="$compiler"
        else
            COMPILERS_LIST="$COMPILERS_LIST,$compiler"
        fi
    done
    COMPILERS_ARG="--compilers $COMPILERS_LIST"
    echo "Compilers args: $COMPILERS_ARG"
fi

echo "Successful compilers: ${SUCCESSFUL_COMPILERS[*]}"

if [ ${#SUCCESSFUL_COMPILERS[@]} -eq 0 ]; then
    echo "ERROR: No compilers succeeded. Cannot generate templates."
    echo ""
    echo "Failure details:"
    for output in "${COMMAND_OUTPUTS[@]}"; do
        echo "$output"
    done
    exit 1
fi

echo $COMPILERS_ARG

OUTPUT=$OUTPUT_DIR/data/$(basename $ASN1_SPEC)
rm -f $OUTPUT_DIR/data/$(basename $ASN1_SPEC)/*.json
python spec_analyzer.py $ASN1_SPEC $OUTPUT
# Only run template generation for successful compilers
if [[ " ${SUCCESSFUL_COMPILERS[*]} " =~ " esnaccng " ]]; then
    echo "python template_creator.py --template $OUTPUT_DIR/templates/esnaccng.mustache --output-dir $OUTPUT_DIR/esnaccng --data $OUTPUT --compatibility $OUTPUT_DIR/compatibility.json $COMPILERS_ARG"
    eval "python template_creator.py --template $OUTPUT_DIR/templates/esnaccng.mustache --output-dir $OUTPUT_DIR/esnaccng --data $OUTPUT --compatibility $OUTPUT_DIR/compatibility.json $COMPILERS_ARG"
fi

if [[ " ${SUCCESSFUL_COMPILERS[*]} " =~ " rasn " ]]; then
    if [ -d "$OUTPUT_DIR/rasn/src/bin" ]; then
        if [ -z "$OUTPUT_DIR" ] || [ "$OUTPUT_DIR" = "/" ] || [ "$OUTPUT_DIR" = "/usr" ] || [ "$OUTPUT_DIR" = "/home" ] || [ "$OUTPUT_DIR" = "/etc" ] || [ "$OUTPUT_DIR" = "/var" ] || [ "$OUTPUT_DIR" = "/opt" ]; then
            echo "ERROR: Refusing to clean unsafe OUTPUT_DIR: $OUTPUT_DIR"
            exit 1
        fi

        # Ensure we're not deleting from git repository root or parent directories
        case "$OUTPUT_DIR" in
            */.git* | */..* | */../* | /.* )
                echo "ERROR: Refusing to clean potentially dangerous path: $OUTPUT_DIR/rasn/src/bin"
                exit 1
                ;;
        esac

        # Additional check: ensure the path contains expected subdirectories
        if [[ "$OUTPUT_DIR/rasn/src/bin" != *"/rasn/src/bin" ]]; then
            echo "ERROR: Path does not contain expected rasn/src/bin structure: $OUTPUT_DIR/rasn/src/bin"
            exit 1
        fi

        rm -rf $OUTPUT_DIR/rasn/src/bin/*
    fi
    python template_creator.py --template $OUTPUT_DIR/templates/rasn.mustache --output-dir $OUTPUT_DIR/rasn/src/bin --data $OUTPUT --compatibility $OUTPUT_DIR/compatibility.json $COMPILERS_ARG
    cd $OUTPUT_DIR/rasn && bash ./update_cargo.sh

fi

cd $OUTPUT_DIR

if [[ " ${SUCCESSFUL_COMPILERS[*]} " =~ " asn1c " ]]; then
    python template_creator.py --template $OUTPUT_DIR/templates/asn1c.mustache --output-dir $OUTPUT_DIR/asn1c --data $OUTPUT --compatibility $OUTPUT_DIR/compatibility.json $COMPILERS_ARG
fi

if [[ " ${SUCCESSFUL_COMPILERS[*]} " =~ " asn1scc " ]]; then
    python template_creator.py --template $OUTPUT_DIR/templates/asn1scc.mustache --output-dir $OUTPUT_DIR/asn1scc --data $OUTPUT --compatibility $OUTPUT_DIR/compatibility.json $COMPILERS_ARG
fi

# CMakeLists generation should include all successful compilers
if [ ${#SUCCESSFUL_COMPILERS[@]} -gt 0 ]; then
    python template_creator.py --template $OUTPUT_DIR/templates/CMakeLists.mustache --output-dir $OUTPUT_DIR/ --data $OUTPUT --compatibility $OUTPUT_DIR/compatibility.json $COMPILERS_ARG
fi


echo "Command execution results:"
for result in "${RESULTS[@]}"; do
    echo "  $result"
done

# Show detailed output for failed commands
if [ ${#COMMAND_OUTPUTS[@]} -gt 0 ]; then
    echo ""
    echo "Failure details:"
    for output in "${COMMAND_OUTPUTS[@]}"; do
        echo "$output"
    done
fi

cd $OUTPUT_DIR

mkdir -p $OUTPUT_DIR/build
cd $OUTPUT_DIR/build
cmake -G Ninja ..
ninja

cd $cwd
