import click, pystache, json, pathlib
from dataclasses import dataclass
from typing import Optional, List, Dict, Any

@dataclass
class TemplateData:
	original_structure_name: str
	title_case_structure_name: str
	type: str
	structure_name: str
	encoding_type: str
	specification_full_path: str
	encoding_function: str
	decoding_function: str
	module_name: str
	specification_file_name: Optional[str] = None
	oracle_encode: Optional[str] = None
	oracle_decode: Optional[str] = None
	bit_to_byte: Optional[str] = None
	fields: Optional[list] = None
	is_jer: bool = False
	is_xer: bool = False

@dataclass
class CMakeTemplateData:
	specification_full_path: str
	has_asn1c_encodings: bool
	has_asn1scc_encodings: bool
	has_esnaccng_encodings: bool
	has_rasn_encodings: bool
	has_asn1tools_encodings: bool
	structures: List[Dict[str, Any]]

def get_encoding_functions(encoding_type: str, structure_name: str):
	"""Generate encoding/decoding functions based on encoding type"""
	renderer = pystache.Renderer()
	template_data = {"encoding_type": encoding_type, "structure_name": structure_name}

	is_jer = encoding_type == "jer"
	is_xer = encoding_type == "xer"

	if encoding_type == "uper" or encoding_type == "aper":
		encoding_function = renderer.render("{{encoding_type}}_encode_to_buffer(&asn_DEF_{{structure_name}}, 0, decoded, payload_data, SHMEM_BUF_LEN);", template_data)
		decoding_function = renderer.render("{{encoding_type}}_decode(0, &asn_DEF_{{structure_name}}, (void **)&decoded, payload_data, *payload_len, 0, 0);", template_data)
		oracle_decode = renderer.render("{{encoding_type}}_decode(0, &asn_DEF_{{structure_name}}, (void **)&new_decoded, payload_data, *payload_len, 0, 0);", template_data)
		oracle_encode = renderer.render("{{encoding_type}}_encode_to_buffer(&asn_DEF_{{structure_name}}, 0, new_decoded, payload_data, SHMEM_BUF_LEN);", template_data)
		bit_to_byte = " + 7) / 8;"
	elif encoding_type == "ber":
		encoding_function = renderer.render("der_encode_to_buffer(&asn_DEF_{{structure_name}}, decoded, payload_data, SHMEM_BUF_LEN);", template_data)
		decoding_function = renderer.render("ber_decode(0, &asn_DEF_{{structure_name}}, (void **)&decoded, payload_data, *payload_len);", template_data)
		oracle_decode = renderer.render("ber_decode(0, &asn_DEF_{{structure_name}}, (void **)&new_decoded, payload_data, *payload_len);", template_data)
		oracle_encode = renderer.render("der_encode_to_buffer(&asn_DEF_{{structure_name}}, new_decoded, payload_data, SHMEM_BUF_LEN);", template_data)
		bit_to_byte = ");"
	elif encoding_type == "oer":
		encoding_function = renderer.render("{{encoding_type}}_encode_to_buffer(&asn_DEF_{{structure_name}}, 0, decoded, payload_data, SHMEM_BUF_LEN);", template_data)
		decoding_function = renderer.render("{{encoding_type}}_decode(0, &asn_DEF_{{structure_name}}, (void **)&decoded, payload_data, *payload_len);", template_data)
		oracle_decode = renderer.render("{{encoding_type}}_decode(0, &asn_DEF_{{structure_name}}, (void **)&new_decoded, payload_data, *payload_len);", template_data)
		oracle_encode = renderer.render("{{encoding_type}}_encode_to_buffer(&asn_DEF_{{structure_name}}, 0, new_decoded, payload_data, SHMEM_BUF_LEN);", template_data)
		bit_to_byte = ");"
	elif encoding_type == "xer":
		# XER uses a wrapper function defined in the template (xer_encode_to_buffer_wrapper)
		encoding_function = renderer.render("xer_encode_to_buffer_wrapper(&asn_DEF_{{structure_name}}, decoded, payload_data, SHMEM_BUF_LEN);", template_data)
		decoding_function = renderer.render("xer_decode(0, &asn_DEF_{{structure_name}}, (void **)&decoded, payload_data, *payload_len);", template_data)
		oracle_decode = renderer.render("xer_decode(0, &asn_DEF_{{structure_name}}, (void **)&new_decoded, payload_data, *payload_len);", template_data)
		oracle_encode = renderer.render("xer_encode_to_buffer_wrapper(&asn_DEF_{{structure_name}}, new_decoded, payload_data, SHMEM_BUF_LEN);", template_data)
		bit_to_byte = ");"
	elif encoding_type == "jer":
		# JER uses a wrapper function defined in the template (jer_encode_to_buffer_wrapper)
		encoding_function = renderer.render("jer_encode_to_buffer_wrapper(&asn_DEF_{{structure_name}}, decoded, payload_data, SHMEM_BUF_LEN);", template_data)
		decoding_function = renderer.render("jer_decode(0, &asn_DEF_{{structure_name}}, (void **)&decoded, payload_data, *payload_len);", template_data)
		oracle_decode = renderer.render("jer_decode(0, &asn_DEF_{{structure_name}}, (void **)&new_decoded, payload_data, *payload_len);", template_data)
		oracle_encode = renderer.render("jer_encode_to_buffer_wrapper(&asn_DEF_{{structure_name}}, new_decoded, payload_data, SHMEM_BUF_LEN);", template_data)
		bit_to_byte = ");"
	else:
		raise ValueError(f"Unsupported encoding type: {encoding_type}")

	return {
		'encoding_function': encoding_function,
		'decoding_function': decoding_function,
		'oracle_decode': oracle_decode,
		'oracle_encode': oracle_encode,
		'bit_to_byte': bit_to_byte,
		'is_jer': is_jer,
		'is_xer': is_xer
	}

def render_template_for_encoding(template_content: str, json_data: Dict[str, Any], encoding_type: str) -> str:
	"""Render one template for one encoding type.

	Shared by the CLI below and by the per-encoding support probe in
	python/encoding_probe.py, so the codec call strings have a single source.
	"""
	renderer = pystache.Renderer()

	template_data_dict = json_data.copy()
	template_data_dict["encoding_type"] = encoding_type
	template_data_dict.update(get_encoding_functions(encoding_type, json_data["structure_name"]))

	return renderer.render(template_content, TemplateData(**template_data_dict))


def process_cmake_template(template_content: str, data_files: List[pathlib.Path],
                          compatibility_data: Dict[str, Any], output_dir_path: pathlib.Path, spec_path: pathlib.Path,
                          supported_compilers: List[str]):
	"""Special processing for CMakeLists template - collect all structures"""
	structures_dict = {}  # Use dict to deduplicate by structure name + spec file
	renderer = pystache.Renderer()

	# Get all compiler types that have encoding types (exclude CMakeLists itself)
	compiler_types = {name: info for name, info in compatibility_data.items()
	                 if 'encoding_types' in info and name in supported_compilers}

	has_asn1c_encodings, has_asn1scc_encodings, has_esnaccng_encodings, has_rasn_encodings, has_asn1tools_encodings = False, False, False, False, False

	# Process each data file
	for data_file in data_files:
		print(f"Processing data file for CMakeLists: {data_file}")

		try:
			with open(data_file, "r") as f:
				json_data = json.load(f)
		except (json.JSONDecodeError, IOError) as e:
			print(f"Error reading file {data_file}: {e}")
			continue

		json_data["specification_full_path"] = str(spec_path)
		json_data["specification_file_name"] = str(spec_path.stem)
		json_data["specification_file_name_with_extension"] = str(spec_path.name)

		print(f"Specification full path: {json_data['specification_full_path']}")

		# Create unique key for this structure
		structure_key = f"{json_data['structure_name']}_{json_data.get('specification_file_name', 'unknown')}"

		# If we haven't seen this structure before, initialize it
		if structure_key not in structures_dict:
			structures_dict[structure_key] = {
				'structure_name': json_data['structure_name'],
				'original_structure_name': json_data['original_structure_name'],
				'title_case_structure_name': json_data['title_case_structure_name'],
				'specification_file_name': json_data.get('specification_file_name', 'unknown'),
				'specification_file_name_with_extension': json_data.get('specification_file_name_with_extension', 'asdasdasdasd'),
				'specification_full_path': json_data.get('specification_full_path', ''),
				'has_asn1c_encodings': False,
				'has_esnaccng_encodings': False,
				'has_asn1scc_encodings': False,
				'has_rasn_encodings': False,
				'has_asn1tools_encodings': False,
				'asn1c_encodings': [],
				'esnaccng_encodings': [],
				'asn1scc_encodings': [],
				'rasn_encodings': [],
				'asn1tools_encodings': []
			}

		structure_data = structures_dict[structure_key]

		# For each compiler type, add supported encodings to appropriate list
		for compiler_name, compiler_info in compiler_types.items():
			for encoding_type in compiler_info['encoding_types']:
				encoding_data = {
					'encoding_type': encoding_type,
					'structure_name': json_data['structure_name'],
					'original_structure_name': json_data['original_structure_name'],
					'title_case_structure_name': json_data['title_case_structure_name'],
					'specification_file_name': json_data.get('specification_file_name', 'unknown'),
					'specification_file_name_with_extension': json_data.get('specification_file_name_with_extension', 'unknown'),
					'specification_full_path': json_data.get('specification_full_path', ''),
					'compiler_name': compiler_name,
					'language': compiler_info['language']
				}


				# Sanitize structure name for CMake target names and variable names (replace hyphens with underscores)
				encoding_data['sanitized_structure_name'] = encoding_data['original_structure_name'].replace('-', '_')

				# Add to appropriate compiler list (avoid duplicates)
				if compiler_name == 'asn1c':
					if encoding_data not in structure_data['asn1c_encodings']:
						has_asn1c_encodings = True
						structure_data['asn1c_encodings'].append(encoding_data)
				elif compiler_name == 'esnaccng':
					if encoding_data not in structure_data['esnaccng_encodings']:
						has_esnaccng_encodings = True
						structure_data['esnaccng_encodings'].append(encoding_data)
				elif compiler_name == 'asn1scc':
					if encoding_data not in structure_data['asn1scc_encodings']:
						has_asn1scc_encodings = True
						structure_data['asn1scc_encodings'].append(encoding_data)
				elif compiler_name == 'rasn':
					if encoding_data not in structure_data['rasn_encodings']:
						has_rasn_encodings = True
						structure_data['rasn_encodings'].append(encoding_data)
				elif compiler_name == 'asn1tools':
					if encoding_data not in structure_data['asn1tools_encodings']:
						has_asn1tools_encodings = True
						structure_data['asn1tools_encodings'].append(encoding_data)

	# Convert dict values to list for template
	all_structures = list(structures_dict.values())

	print(f"Total unique structures found: {len(all_structures)}")

	# Create template data with all structures
	cmake_data = CMakeTemplateData(specification_full_path=str(spec_path), has_asn1c_encodings=has_asn1c_encodings, has_asn1scc_encodings=has_asn1scc_encodings, has_esnaccng_encodings=has_esnaccng_encodings, has_rasn_encodings=has_rasn_encodings, has_asn1tools_encodings=has_asn1tools_encodings, structures=all_structures)

	# Render the template
	rendered = renderer.render(template_content, cmake_data)

	# Generate single CMakeLists.txt
	output_path = output_dir_path / "CMakeLists.txt"
	with open(output_path, "w") as f:
		f.write(rendered)

	print(f"Generated: {output_path}")

@click.command()
@click.option("--template", type=click.Path(exists=True), required=True)
@click.option("--output-dir", type=click.Path(), required=True)
@click.option("--data", type=click.Path(exists=True), required=True)
@click.option("--compatibility", type=click.Path(exists=True), default="compatibility.json")
@click.option("--compilers", type=str,
              default="asn1c esnaccng asn1scc rasn asn1tools",
              help="List of ASN.1 compilers to include (default: all)")
def main(template, output_dir, data, compatibility, compilers):
	# Convert string paths to pathlib.Path objects
	template_path = pathlib.Path(template)
	output_dir_path = pathlib.Path(output_dir)
	data_path = pathlib.Path(data)
	compatibility_path = pathlib.Path(compatibility)

	# Ensure output directory exists
	output_dir_path.mkdir(parents=True, exist_ok=True)

	with open(template_path, "r") as f:
		template_content = f.read()

	# Load compatibility data once
	with open(compatibility_path, "r") as f:
		compatibility_data = json.load(f)

	template_name = template_path.stem

	if template_name not in compatibility_data:
		raise ValueError(f"Template '{template_name}' not found in compatibility configuration")

	# For non-CMakeLists templates, check if the template corresponds to a supported compiler
	compilers = compilers.split(',')
	if template_name != "CMakeLists" and template_name not in compilers:
		print(f"Skipping template '{template_name}' - not in supported compilers: {list(compilers)}")
		return

	# Check if data_path is a file or directory
	if data_path.is_file():
		data_files = [data_path]
	elif data_path.is_dir():
		# Get all JSON files in the directory
		data_files = list(data_path.glob("*.json"))
		if not data_files:
			print(f"No JSON files found in directory: {data_path}")
			return
	else:
		raise ValueError(f"Data path does not exist: {data_path}")

	# Special handling for CMakeLists template
	if template_name == "CMakeLists":
		spec_path = None
		for data_file in data_files:
			print(f"Processing data file: {data_file}")

			try:
				with open(data_file, "r") as f:
					json_data = json.load(f)
			except json.JSONDecodeError as e:
				print(f"Error parsing JSON file {data_file}: {e}")
				continue
			except Exception as e:
				print(f"Error reading file {data_file}: {e}")
				continue

			spec_path = pathlib.Path(json_data["specification_full_path"])

			if spec_path.is_file():
				break

		assert spec_path is not None
		process_cmake_template(template_content, data_files, compatibility_data, output_dir_path, spec_path, list(compilers))
		return

	# Regular template processing for other templates
	supported_encodings = compatibility_data[template_name]["encoding_types"]

	# Process each data file
	for data_file in data_files:
		print(f"Processing data file: {data_file}")

		try:
			with open(data_file, "r") as f:
				json_data = json.load(f)
		except json.JSONDecodeError as e:
			print(f"Error parsing JSON file {data_file}: {e}")
			continue
		except Exception as e:
			print(f"Error reading file {data_file}: {e}")
			continue

		json_data["specification_file_name"] = pathlib.Path(json_data["specification_full_path"]).stem

		for encoding_type in supported_encodings:
			print(f"Generating template for {template_name} with encoding type: {encoding_type}")

			rendered = render_template_for_encoding(template_content, json_data, encoding_type)

			# Generate output filename with encoding type
			output_filename = f"{template_name}_{json_data['original_structure_name']}_{encoding_type}.{compatibility_data[template_name]['language']}"
			output_path = output_dir_path / output_filename

			# Skip some types with rasn, these types don't exist in rasn
			# if template_name == "rasn" and json_data["type"] in ["CLASS"]:
			# 	print(f"Skipping generation for rasn with structure type: {json_data['structure_type']}")
			# 	continue

			with open(output_path, "w") as f:
				f.write(rendered)

			print(f"Generated: {output_path}")

if __name__ == "__main__":
	main()