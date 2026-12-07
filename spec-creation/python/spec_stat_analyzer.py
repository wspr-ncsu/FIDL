from pathlib import Path
import sys, json, click, traceback
import csv
import statistics
from pycrate_asn1c.asnproc import *


from StatCollector import Stats

stats = dict()

def write_comprehensive_summary_csv(stats_dict, output_dir):
	"""Write a comprehensive summary CSV with all statistics consolidated into one file."""
	output_path = Path(output_dir)
	output_path.mkdir(parents=True, exist_ok=True)

	summary_csv_file = output_path / "asn1_comprehensive_summary.csv"

	with open(summary_csv_file, 'w', newline='', encoding='utf-8') as csvfile:
		writer = csv.writer(csvfile)

		# Write header
		writer.writerow([
			'Module', 'Statistic_Category', 'Statistic_Type', 'ASN1_Type',
			'Min', 'Max', 'Median', 'Average', 'Total_Count', 'Total_Items',
			'Sample_Count', 'All_Values'
		])

		for mod, stat in stats_dict.items():
			# 1. Type Usage Statistics
			if stat.FieldCounts:
				type_counts = list(stat.FieldCounts.values())
				writer.writerow([
					mod, 'Type_Usage', 'Type_Counts', 'ALL_TYPES',
					min(type_counts), max(type_counts), statistics.median(type_counts),
					round(statistics.mean(type_counts), 2), sum(type_counts), len(stat.FieldCounts),
					len(type_counts), ','.join(map(str, sorted(type_counts)))
				])

				for type_name, count in stat.FieldCounts.items():
					writer.writerow([
						mod, 'Type_Usage', 'Individual_Type_Count', type_name,
						count, count, count, count, count, 1, 1, str(count)
					])

			# 2. Field Count Statistics
			target_types = ["SEQUENCE", "SET", "SET OF", "SEQUENCE OF", "CHOICE"]
			for type_name in target_types:
				if type_name in stat.FieldsPerInstance and stat.FieldsPerInstance[type_name]:
					field_counts = stat.FieldsPerInstance[type_name]
					writer.writerow([
						mod, 'Field_Counts', 'Fields_Per_Instance', type_name,
						min(field_counts), max(field_counts), statistics.median(field_counts),
						round(statistics.mean(field_counts), 2), sum(field_counts), len(field_counts),
						len(field_counts), ','.join(map(str, sorted(field_counts)))
					])

			# 3. Optional Field Statistics
			optional_target_types = ["SEQUENCE", "SET"]
			for type_name in optional_target_types:
				if type_name in stat.OptionalFieldsPerInstance and stat.OptionalFieldsPerInstance[type_name]:
					optional_counts = stat.OptionalFieldsPerInstance[type_name]
					writer.writerow([
						mod, 'Optional_Fields', 'Optional_Count_Per_Instance', type_name,
						min(optional_counts), max(optional_counts), statistics.median(optional_counts),
						round(statistics.mean(optional_counts), 2), sum(optional_counts), len(optional_counts),
						len(optional_counts), ','.join(map(str, sorted(optional_counts)))
					])

					# Optional field ratios
					if type_name in stat.OptionalFieldRatios:
						optional_ratios = stat.OptionalFieldRatios[type_name]
						writer.writerow([
							mod, 'Optional_Fields', 'Optional_Ratio_Per_Instance', type_name,
							round(min(optional_ratios), 3), round(max(optional_ratios), 3),
							round(statistics.median(optional_ratios), 3), round(statistics.mean(optional_ratios), 3),
							'-', len(optional_ratios), len(optional_ratios),
							','.join([str(round(r, 3)) for r in sorted(optional_ratios)])
						])

			# 4. Nesting/Indentation Level Statistics
			for type_name in target_types:
				if type_name in stat.IndentLevels and stat.IndentLevels[type_name]:
					indent_levels = stat.IndentLevels[type_name]
					writer.writerow([
						mod, 'Nesting_Levels', 'Indentation_Levels', type_name,
						min(indent_levels), max(indent_levels), statistics.median(indent_levels),
						round(statistics.mean(indent_levels), 2), sum(indent_levels), len(indent_levels),
						len(indent_levels), ','.join(map(str, sorted(indent_levels)))
					])

			# 5. Constraint Statistics
			if stat.ConstraintCounts:
				constraint_counts = list(stat.ConstraintCounts.values())
				writer.writerow([
					mod, 'Constraints', 'Constraint_Type_Counts', 'ALL_CONSTRAINT_TYPES',
					min(constraint_counts), max(constraint_counts), statistics.median(constraint_counts),
					round(statistics.mean(constraint_counts), 2), sum(constraint_counts), len(stat.ConstraintCounts),
					len(constraint_counts), ','.join(map(str, sorted(constraint_counts)))
				])

				for constraint_type, count in stat.ConstraintCounts.items():
					writer.writerow([
						mod, 'Constraints', 'Individual_Constraint_Type_Count', constraint_type,
						count, count, count, count, count, 1, 1, str(count)
					])

			# Constraints per field
			for asn1_type, field_constraints in stat.ConstraintsPerField.items():
				if field_constraints:
					writer.writerow([
						mod, 'Constraints', 'Constraints_Per_Field', asn1_type,
						min(field_constraints), max(field_constraints), statistics.median(field_constraints),
						round(statistics.mean(field_constraints), 2), sum(field_constraints), len(field_constraints),
						len(field_constraints), ','.join(map(str, sorted(field_constraints)))
					])

			# 6. Extension Statistics
			if stat.ExtensionCounts:
				extension_counts = list(stat.ExtensionCounts.values())
				writer.writerow([
					mod, 'Extensions', 'Extension_Counts', 'ALL_TYPES_WITH_EXTENSIONS',
					min(extension_counts), max(extension_counts), statistics.median(extension_counts),
					round(statistics.mean(extension_counts), 2), sum(extension_counts), len(stat.ExtensionCounts),
					len(extension_counts), ','.join(map(str, sorted(extension_counts)))
				])

				for asn1_type, count in stat.ExtensionCounts.items():
					writer.writerow([
						mod, 'Extensions', 'Individual_Extension_Count', asn1_type,
						count, count, count, count, count, 1, 1, str(count)
					])

			# 7. Tag Statistics
			if stat.TagCounts:
				tag_counts = list(stat.TagCounts.values())
				writer.writerow([
					mod, 'Tags', 'Tag_Counts', 'ALL_TAGGED_TYPES',
					min(tag_counts), max(tag_counts), statistics.median(tag_counts),
					round(statistics.mean(tag_counts), 2), sum(tag_counts), len(stat.TagCounts),
					len(tag_counts), ','.join(map(str, sorted(tag_counts)))
				])

				for asn1_type, count in stat.TagCounts.items():
					writer.writerow([
						mod, 'Tags', 'Individual_Tag_Count', asn1_type,
						count, count, count, count, count, 1, 1, str(count)
					])

			# Implicit tag statistics
			if stat.ImplicitTagCounts:
				implicit_counts = list(stat.ImplicitTagCounts.values())
				writer.writerow([
					mod, 'Tags', 'Implicit_Tag_Counts', 'ALL_IMPLICIT_TAGGED_TYPES',
					min(implicit_counts), max(implicit_counts), statistics.median(implicit_counts),
					round(statistics.mean(implicit_counts), 2), sum(implicit_counts), len(stat.ImplicitTagCounts),
					len(implicit_counts), ','.join(map(str, sorted(implicit_counts)))
				])

				for asn1_type, count in stat.ImplicitTagCounts.items():
					writer.writerow([
						mod, 'Tags', 'Individual_Implicit_Tag_Count', asn1_type,
						count, count, count, count, count, 1, 1, str(count)
					])

			# Explicit tag statistics
			if stat.ExplicitTagCounts:
				explicit_counts = list(stat.ExplicitTagCounts.values())
				writer.writerow([
					mod, 'Tags', 'Explicit_Tag_Counts', 'ALL_EXPLICIT_TAGGED_TYPES',
					min(explicit_counts), max(explicit_counts), statistics.median(explicit_counts),
					round(statistics.mean(explicit_counts), 2), sum(explicit_counts), len(stat.ExplicitTagCounts),
					len(explicit_counts), ','.join(map(str, sorted(explicit_counts)))
				])

				for asn1_type, count in stat.ExplicitTagCounts.items():
					writer.writerow([
						mod, 'Tags', 'Individual_Explicit_Tag_Count', asn1_type,
						count, count, count, count, count, 1, 1, str(count)
					])

	print(f"Comprehensive summary statistics written to: {summary_csv_file}")
	return summary_csv_file

def write_global_summary_csv(stats_dict, output_dir):
	"""Write a CSV file with global statistics across all modules."""
	output_path = Path(output_dir)
	output_path.mkdir(parents=True, exist_ok=True)

	global_csv_file = output_path / "asn1_global_summary.csv"

	with open(global_csv_file, 'w', newline='', encoding='utf-8') as csvfile:
		writer = csv.writer(csvfile)

		# Write header
		writer.writerow([
			'Statistic_Category', 'Statistic_Type', 'ASN1_Type',
			'Min', 'Max', 'Median', 'Average', 'Total_Count',
			'Total_Modules', 'Sample_Count', 'All_Values'
		])

		# 1. Overall totals
		total_types = 0
		total_constraints = 0
		total_extensions = 0
		total_tags = 0

		for mod, stat in stats_dict.items():
			if stat.FieldCounts:
				total_types += sum(stat.FieldCounts.values())
			if stat.ConstraintCounts:
				total_constraints += sum(stat.ConstraintCounts.values())
			if stat.ExtensionCounts:
				total_extensions += sum(stat.ExtensionCounts.values())
			if stat.TagCounts:
				total_tags += sum(stat.TagCounts.values())

		writer.writerow([
			'Overall', 'Total_Types', 'ALL',
			total_types, total_types, total_types, total_types, total_types,
			len(stats_dict), 1, str(total_types)
		])
		writer.writerow([
			'Overall', 'Total_Constraints', 'ALL',
			total_constraints, total_constraints, total_constraints, total_constraints, total_constraints,
			len(stats_dict), 1, str(total_constraints)
		])
		writer.writerow([
			'Overall', 'Total_Extensions', 'ALL',
			total_extensions, total_extensions, total_extensions, total_extensions, total_extensions,
			len(stats_dict), 1, str(total_extensions)
		])
		writer.writerow([
			'Overall', 'Total_Tags', 'ALL',
			total_tags, total_tags, total_tags, total_tags, total_tags,
			len(stats_dict), 1, str(total_tags)
		])

		# 2. Aggregate type usage
		type_counts_per_module = {}
		for mod, stat in stats_dict.items():
			if stat.FieldCounts:
				for type_name, count in stat.FieldCounts.items():
					if type_name not in type_counts_per_module:
						type_counts_per_module[type_name] = []
					type_counts_per_module[type_name].append(count)

		for type_name, counts in type_counts_per_module.items():
			total_count = sum(counts)
			writer.writerow([
				'Type_Usage', 'Aggregate_Type_Count', type_name,
				min(counts), max(counts), statistics.median(counts),
				round(statistics.mean(counts), 2), total_count,
				len(stats_dict), len(counts), ','.join(map(str, sorted(counts)))
			])

		# 3. Aggregate field count statistics
		target_types = ["SEQUENCE", "SET", "SET OF", "SEQUENCE OF", "CHOICE"]
		for type_name in target_types:
			all_field_counts = []
			for mod, stat in stats_dict.items():
				if type_name in stat.FieldsPerInstance and stat.FieldsPerInstance[type_name]:
					all_field_counts.extend(stat.FieldsPerInstance[type_name])

			if all_field_counts:
				writer.writerow([
					'Field_Counts', 'Aggregate_Fields_Per_Instance', type_name,
					min(all_field_counts), max(all_field_counts), statistics.median(all_field_counts),
					round(statistics.mean(all_field_counts), 2), sum(all_field_counts), len(stats_dict),
					len(all_field_counts), ','.join(map(str, sorted(all_field_counts)))
				])

		# 4. Aggregate optional field ratios
		optional_target_types = ["SEQUENCE", "SET"]
		for type_name in optional_target_types:
			all_ratios = []
			for mod, stat in stats_dict.items():
				if type_name in stat.OptionalFieldRatios and stat.OptionalFieldRatios[type_name]:
					all_ratios.extend(stat.OptionalFieldRatios[type_name])

			if all_ratios:
				writer.writerow([
					'Optional_Fields', 'Aggregate_Optional_Ratios', type_name,
					round(min(all_ratios), 3), round(max(all_ratios), 3), round(statistics.median(all_ratios), 3),
					round(statistics.mean(all_ratios), 3), '-', len(stats_dict),
					len(all_ratios), ','.join([str(round(r, 3)) for r in sorted(all_ratios)])
				])

		# 5. Aggregate nesting levels
		for type_name in target_types:
			all_levels = []
			for mod, stat in stats_dict.items():
				if type_name in stat.IndentLevels and stat.IndentLevels[type_name]:
					all_levels.extend(stat.IndentLevels[type_name])

			if all_levels:
				writer.writerow([
					'Nesting_Levels', 'Aggregate_Nesting_Levels', type_name,
					min(all_levels), max(all_levels), statistics.median(all_levels),
					round(statistics.mean(all_levels), 2), sum(all_levels), len(stats_dict),
					len(all_levels), ','.join(map(str, sorted(all_levels)))
				])

		# 6. Aggregate tag usage
		tag_counts_per_module = {}
		implicit_counts_per_module = {}
		explicit_counts_per_module = {}

		for mod, stat in stats_dict.items():
			if stat.TagCounts:
				for type_name, count in stat.TagCounts.items():
					if type_name not in tag_counts_per_module:
						tag_counts_per_module[type_name] = []
					tag_counts_per_module[type_name].append(count)

			if stat.ImplicitTagCounts:
				for type_name, count in stat.ImplicitTagCounts.items():
					if type_name not in implicit_counts_per_module:
						implicit_counts_per_module[type_name] = []
					implicit_counts_per_module[type_name].append(count)

			if stat.ExplicitTagCounts:
				for type_name, count in stat.ExplicitTagCounts.items():
					if type_name not in explicit_counts_per_module:
						explicit_counts_per_module[type_name] = []
					explicit_counts_per_module[type_name].append(count)

		# Write aggregate tag statistics
		for type_name, counts in tag_counts_per_module.items():
			total_count = sum(counts)
			writer.writerow([
				'Tags', 'Aggregate_Tag_Count', type_name,
				min(counts), max(counts), statistics.median(counts),
				round(statistics.mean(counts), 2), total_count,
				len(stats_dict), len(counts), ','.join(map(str, sorted(counts)))
			])

		for type_name, counts in implicit_counts_per_module.items():
			total_count = sum(counts)
			writer.writerow([
				'Tags', 'Aggregate_Implicit_Tag_Count', type_name,
				min(counts), max(counts), statistics.median(counts),
				round(statistics.mean(counts), 2), total_count,
				len(stats_dict), len(counts), ','.join(map(str, sorted(counts)))
			])

		for type_name, counts in explicit_counts_per_module.items():
			total_count = sum(counts)
			writer.writerow([
				'Tags', 'Aggregate_Explicit_Tag_Count', type_name,
				min(counts), max(counts), statistics.median(counts),
				round(statistics.mean(counts), 2), total_count,
				len(stats_dict), len(counts), ','.join(map(str, sorted(counts)))
			])

		# 7. Aggregate extension usage
		extension_counts_per_module = {}
		for mod, stat in stats_dict.items():
			if stat.ExtensionCounts:
				for type_name, count in stat.ExtensionCounts.items():
					if type_name not in extension_counts_per_module:
						extension_counts_per_module[type_name] = []
					extension_counts_per_module[type_name].append(count)

		for type_name, counts in extension_counts_per_module.items():
			total_count = sum(counts)
			writer.writerow([
				'Extensions', 'Aggregate_Extension_Count', type_name,
				min(counts), max(counts), statistics.median(counts),
				round(statistics.mean(counts), 2), total_count,
				len(stats_dict), len(counts), ','.join(map(str, sorted(counts)))
			])

		# 8. Aggregate constraint usage
		constraint_counts_per_module = {}
		for mod, stat in stats_dict.items():
			if stat.ConstraintCounts:
				for constraint_type, count in stat.ConstraintCounts.items():
					if constraint_type not in constraint_counts_per_module:
						constraint_counts_per_module[constraint_type] = []
					constraint_counts_per_module[constraint_type].append(count)

		for constraint_type, counts in constraint_counts_per_module.items():
			total_count = sum(counts)
			writer.writerow([
				'Constraints', 'Aggregate_Constraint_Count', constraint_type,
				min(counts), max(counts), statistics.median(counts),
				round(statistics.mean(counts), 2), total_count,
				len(stats_dict), len(counts), ','.join(map(str, sorted(counts)))
			])

	print(f"Global summary statistics written to: {global_csv_file}")
	return global_csv_file

def generate_summary_report(stats_dict, output_dir):
	"""Generate a human-readable summary report from the statistics."""
	output_path = Path(output_dir)
	output_path.mkdir(parents=True, exist_ok=True)

	report_file = output_path / "asn1_summary_report.txt"

	with open(report_file, 'w', encoding='utf-8') as f:
		f.write("ASN.1 Specification Statistics Summary Report\n")
		f.write("=" * 50 + "\n\n")

		# Overall statistics across all modules
		all_modules = list(stats_dict.keys())
		f.write(f"Total Modules Analyzed: {len(all_modules)}\n")
		f.write(f"Modules: {', '.join(all_modules)}\n\n")

		# Aggregate statistics
		total_types = 0
		total_fields = 0
		total_constraints = 0
		total_extensions = 0
		total_tags = 0

		for mod, stat in stats_dict.items():
			if stat.FieldCounts:
				total_types += sum(stat.FieldCounts.values())
			if stat.ConstraintCounts:
				total_constraints += sum(stat.ConstraintCounts.values())
			if stat.ExtensionCounts:
				total_extensions += sum(stat.ExtensionCounts.values())
			if stat.TagCounts:
				total_tags += sum(stat.TagCounts.values())

		f.write("OVERALL STATISTICS (Across All Modules)\n")
		f.write("-" * 40 + "\n")
		f.write(f"Total Types Defined: {total_types}\n")
		f.write(f"Total Constraints: {total_constraints}\n")
		f.write(f"Total Extensions: {total_extensions}\n")
		f.write(f"Total Tags: {total_tags}\n\n")

		# Aggregate type usage across all modules
		aggregate_type_counts = {}
		for mod, stat in stats_dict.items():
			if stat.FieldCounts:
				for type_name, count in stat.FieldCounts.items():
					if type_name not in aggregate_type_counts:
						aggregate_type_counts[type_name] = 0
					aggregate_type_counts[type_name] += count

		if aggregate_type_counts:
			f.write("Aggregate Type Usage:\n")
			for type_name, count in sorted(aggregate_type_counts.items(), key=lambda x: x[1], reverse=True):
				f.write(f"  {type_name}: {count}\n")
			f.write("\n")

		# Aggregate field count statistics
		f.write("Aggregate Field Count Statistics:\n")
		target_types = ["SEQUENCE", "SET", "SET OF", "SEQUENCE OF", "CHOICE"]
		for type_name in target_types:
			all_field_counts = []
			for mod, stat in stats_dict.items():
				if type_name in stat.FieldsPerInstance and stat.FieldsPerInstance[type_name]:
					all_field_counts.extend(stat.FieldsPerInstance[type_name])

			if all_field_counts:
				f.write(f"  {type_name}: min={min(all_field_counts)}, max={max(all_field_counts)}, ")
				f.write(f"avg={statistics.mean(all_field_counts):.1f}, instances={len(all_field_counts)}\n")
		f.write("\n")

		# Aggregate optional field ratios
		f.write("Aggregate Optional Field Ratios:\n")
		optional_target_types = ["SEQUENCE", "SET"]
		for type_name in optional_target_types:
			all_ratios = []
			for mod, stat in stats_dict.items():
				if type_name in stat.OptionalFieldRatios and stat.OptionalFieldRatios[type_name]:
					all_ratios.extend(stat.OptionalFieldRatios[type_name])

			if all_ratios:
				f.write(f"  {type_name}: min={min(all_ratios):.1%}, max={max(all_ratios):.1%}, ")
				f.write(f"avg={statistics.mean(all_ratios):.1%}\n")
		f.write("\n")

		# Aggregate nesting levels
		f.write("Aggregate Nesting Levels:\n")
		for type_name in target_types:
			all_levels = []
			for mod, stat in stats_dict.items():
				if type_name in stat.IndentLevels and stat.IndentLevels[type_name]:
					all_levels.extend(stat.IndentLevels[type_name])

			if all_levels:
				f.write(f"  {type_name}: min={min(all_levels)}, max={max(all_levels)}, ")
				f.write(f"avg={statistics.mean(all_levels):.1f}\n")
		f.write("\n")

		# Aggregate tag usage
		aggregate_tag_counts = {}
		aggregate_implicit_counts = {}
		aggregate_explicit_counts = {}

		for mod, stat in stats_dict.items():
			if stat.TagCounts:
				for type_name, count in stat.TagCounts.items():
					if type_name not in aggregate_tag_counts:
						aggregate_tag_counts[type_name] = 0
					aggregate_tag_counts[type_name] += count

			if stat.ImplicitTagCounts:
				for type_name, count in stat.ImplicitTagCounts.items():
					if type_name not in aggregate_implicit_counts:
						aggregate_implicit_counts[type_name] = 0
					aggregate_implicit_counts[type_name] += count

			if stat.ExplicitTagCounts:
				for type_name, count in stat.ExplicitTagCounts.items():
					if type_name not in aggregate_explicit_counts:
						aggregate_explicit_counts[type_name] = 0
					aggregate_explicit_counts[type_name] += count

		if aggregate_tag_counts:
			f.write("Aggregate Tag Usage:\n")
			total_tagged_all = sum(aggregate_tag_counts.values())
			total_implicit_all = sum(aggregate_implicit_counts.values())
			total_explicit_all = sum(aggregate_explicit_counts.values())

			f.write(f"  Total tagged items: {total_tagged_all}\n")
			f.write(f"  Implicit tags: {total_implicit_all} ({total_implicit_all/total_tagged_all*100:.1f}%)\n")
			f.write(f"  Explicit tags: {total_explicit_all} ({total_explicit_all/total_tagged_all*100:.1f}%)\n")

			f.write("  By type:\n")
			for type_name in sorted(aggregate_tag_counts.keys()):
				total_for_type = aggregate_tag_counts[type_name]
				implicit_for_type = aggregate_implicit_counts.get(type_name, 0)
				explicit_for_type = aggregate_explicit_counts.get(type_name, 0)
				f.write(f"    {type_name}: {total_for_type} total ({implicit_for_type} implicit, {explicit_for_type} explicit)\n")
		f.write("\n")

		# Aggregate extension usage
		aggregate_extension_counts = {}
		for mod, stat in stats_dict.items():
			if stat.ExtensionCounts:
				for type_name, count in stat.ExtensionCounts.items():
					if type_name not in aggregate_extension_counts:
						aggregate_extension_counts[type_name] = 0
					aggregate_extension_counts[type_name] += count

		if aggregate_extension_counts:
			f.write("Aggregate Extension Usage:\n")
			total_with_extensions_all = sum(aggregate_extension_counts.values())
			f.write(f"  Total types with extensions: {total_with_extensions_all}\n")
			for type_name, count in sorted(aggregate_extension_counts.items(), key=lambda x: x[1], reverse=True):
				f.write(f"    {type_name}: {count}\n")
		f.write("\n")

		# Aggregate constraint usage
		aggregate_constraint_counts = {}
		for mod, stat in stats_dict.items():
			if stat.ConstraintCounts:
				for constraint_type, count in stat.ConstraintCounts.items():
					if constraint_type not in aggregate_constraint_counts:
						aggregate_constraint_counts[constraint_type] = 0
					aggregate_constraint_counts[constraint_type] += count

		if aggregate_constraint_counts:
			f.write("Aggregate Constraint Usage:\n")
			total_constraints_all = sum(aggregate_constraint_counts.values())
			f.write(f"  Total constraints: {total_constraints_all}\n")
			for constraint_type, count in sorted(aggregate_constraint_counts.items(), key=lambda x: x[1], reverse=True):
				f.write(f"    {constraint_type}: {count}\n")
		f.write("\n" + "=" * 60 + "\n\n")

		f.write("MODULE-BY-MODULE BREAKDOWN\n")
		f.write("=" * 30 + "\n\n")

		# Module-by-module breakdown
		for mod, stat in stats_dict.items():
			f.write(f"MODULE: {mod}\n")
			f.write("-" * (8 + len(mod)) + "\n")

			# Type usage in this module
			if stat.FieldCounts:
				f.write("Type Usage:\n")
				for type_name, count in sorted(stat.FieldCounts.items(), key=lambda x: x[1], reverse=True):
					f.write(f"  {type_name}: {count}\n")
				f.write("\n")

			# Field count statistics
			f.write("Field Count Statistics:\n")
			target_types = ["SEQUENCE", "SET", "SET OF", "SEQUENCE OF", "CHOICE"]
			for type_name in target_types:
				if type_name in stat.FieldsPerInstance and stat.FieldsPerInstance[type_name]:
					field_counts = stat.FieldsPerInstance[type_name]
					f.write(f"  {type_name}: min={min(field_counts)}, max={max(field_counts)}, ")
					f.write(f"avg={statistics.mean(field_counts):.1f}, instances={len(field_counts)}\n")
			f.write("\n")

			# Optional field ratios for SEQUENCE and SET
			optional_target_types = ["SEQUENCE", "SET"]
			f.write("Optional Field Ratios:\n")
			for type_name in optional_target_types:
				if type_name in stat.OptionalFieldRatios and stat.OptionalFieldRatios[type_name]:
					ratios = stat.OptionalFieldRatios[type_name]
					f.write(f"  {type_name}: min={min(ratios):.1%}, max={max(ratios):.1%}, ")
					f.write(f"avg={statistics.mean(ratios):.1%}\n")
			f.write("\n")

			# Nesting levels
			f.write("Nesting Levels:\n")
			for type_name in target_types:
				if type_name in stat.IndentLevels and stat.IndentLevels[type_name]:
					levels = stat.IndentLevels[type_name]
					f.write(f"  {type_name}: min={min(levels)}, max={max(levels)}, ")
					f.write(f"avg={statistics.mean(levels):.1f}\n")
			f.write("\n")

			# Tag usage
			if stat.TagCounts:
				f.write("Tag Usage:\n")
				total_tagged = sum(stat.TagCounts.values())
				implicit_tagged = sum(stat.ImplicitTagCounts.values()) if stat.ImplicitTagCounts else 0
				explicit_tagged = sum(stat.ExplicitTagCounts.values()) if stat.ExplicitTagCounts else 0
				f.write(f"  Total tagged items: {total_tagged}\n")
				f.write(f"  Implicit tags: {implicit_tagged} ({implicit_tagged/total_tagged*100:.1f}%)\n")
				f.write(f"  Explicit tags: {explicit_tagged} ({explicit_tagged/total_tagged*100:.1f}%)\n")
			f.write("\n")

			# Extension usage
			if stat.ExtensionCounts:
				f.write("Extension Usage:\n")
				total_with_extensions = sum(stat.ExtensionCounts.values())
				f.write(f"  Types with extensions: {total_with_extensions}\n")
				for asn1_type, count in stat.ExtensionCounts.items():
					f.write(f"    {asn1_type}: {count}\n")
			f.write("\n")

			# Constraint usage
			if stat.ConstraintCounts:
				f.write("Constraint Usage:\n")
				total_constraints_module = sum(stat.ConstraintCounts.values())
				f.write(f"  Total constraints: {total_constraints_module}\n")
				for constraint_type, count in sorted(stat.ConstraintCounts.items(), key=lambda x: x[1], reverse=True):
					f.write(f"    {constraint_type}: {count}\n")
			f.write("\n" + "=" * 50 + "\n\n")

	print(f"Summary report written to: {report_file}")
	return report_file

def analyze_asn1_spec(spec_folder, output_dir):
	"""Analyze an ASN.1 specification folder and give stats about the types and structures that exist within all specs of that folder."""
	spec_path = Path(spec_folder)

	analyzed_mods = set()
	spec_content = []

	# Also process files in the modules subfolder if it exists
	modules_path = spec_path / "modules"
	if modules_path.exists() and modules_path.is_dir():
		for file_path in modules_path.iterdir():
			if file_path.is_dir():
				continue

			print(f"Analyzing {file_path}")
			try:
				# Try multiple encodings to handle different file formats
				content = None
				for encoding in ['utf-8', 'latin-1', 'cp1252', 'iso-8859-1']:
					try:
						with open(file_path, 'r', encoding=encoding) as f:
							content = f.read()
						print(f"Successfully read {file_path} with {encoding} encoding")
						break
					except UnicodeDecodeError:
						continue

				if content is not None:
					spec_content.append(content)
				else:
					print(f"Could not decode {file_path} with any supported encoding")
			except Exception as e:
				print(f"Error processing {file_path}: {e}")
				traceback.print_exc()

	# spec_path = ["/data/asn1_specs/modules/F1AP-IEs.asn", "/data/asn1_specs/modules/F1AP-PDU-Contents.asn", "/data/asn1_specs/modules/F1AP-Constants.asn", "/data/asn1_specs/modules/F1AP-CommonDataTypes.asn", "/data/asn1_specs/modules/F1AP-Containers.asn"]
	# spec_path = ["/data/asn1_specs/bbproto.asn1"]

	# Process files in the main spec folder
	for file_path in spec_path.iterdir():
	# for file_path in spec_path:
		if file_path.is_dir():
			continue

		print(f"Analyzing {file_path}")
		try:
			# Try multiple encodings to handle different file formats
			content = None
			for encoding in ['utf-8', 'latin-1', 'cp1252', 'iso-8859-1']:
				try:
					with open(file_path, 'r', encoding=encoding) as f:
						content = f.read()
					print(f"Successfully read {file_path} with {encoding} encoding")
					break
				except UnicodeDecodeError:
					continue

			if content is not None:
				spec_content.append(content)
			else:
				print(f"Could not decode {file_path} with any supported encoding")
		except Exception as e:
			print(f"Error processing {file_path}: {e}")
			traceback.print_exc()

	try:
		# Join all spec content into a single string for compile_text
		combined_spec_content = '\n'.join(spec_content)
		spec_obj = compile_text(combined_spec_content)
	except Exception as e:
		print(f"Error compiling spec: {e}, skipping...")
		traceback.print_exc()
		return

	for mod in GLOBAL.MOD:
		if mod == "_IMPL_" or mod == "_USER_" or mod in analyzed_mods:
			continue

		analyzed_mods.add(mod)

		print(f"Showing type definitions for module {mod}")

		# First pass: analyze all types and build dependency graph
		analyze_type_dependencies(GLOBAL.MOD[mod]._dict, mod)

		# Second pass: calculate nesting levels based on dependencies
		calculate_nesting_levels(mod)

def collect_tag_stats(item_obj, item_name, mod):
	"""Collect tag statistics for any item."""
	if mod not in stats:
		stats[mod] = Stats()

	asn1_type = item_obj.TYPE

	# Check if item has tags
	if item_obj._tag is not None:
		tag_info = item_obj.get_tag()

		# Count items with tags by ASN.1 type
		if asn1_type not in stats[mod].TagCounts:
			stats[mod].TagCounts[asn1_type] = 0
		stats[mod].TagCounts[asn1_type] += 1

		# Track item names that have tags
		if asn1_type not in stats[mod].ItemsWithTags:
			stats[mod].ItemsWithTags[asn1_type] = []
		stats[mod].ItemsWithTags[asn1_type].append(item_name)

		# Track tag values
		if asn1_type not in stats[mod].TagValues:
			stats[mod].TagValues[asn1_type] = []
		stats[mod].TagValues[asn1_type].append(tag_info)

		# Check for implicit tags
		if "IMPLICIT" in str(tag_info):
			if asn1_type not in stats[mod].ImplicitTagCounts:
				stats[mod].ImplicitTagCounts[asn1_type] = 0
			stats[mod].ImplicitTagCounts[asn1_type] += 1

			if asn1_type not in stats[mod].ItemsWithImplicitTags:
				stats[mod].ItemsWithImplicitTags[asn1_type] = []
			stats[mod].ItemsWithImplicitTags[asn1_type].append(item_name)

		# Check for explicit tags
		if "EXPLICIT" in str(tag_info):
			if asn1_type not in stats[mod].ExplicitTagCounts:
				stats[mod].ExplicitTagCounts[asn1_type] = 0
			stats[mod].ExplicitTagCounts[asn1_type] += 1

			if asn1_type not in stats[mod].ItemsWithExplicitTags:
				stats[mod].ItemsWithExplicitTags[asn1_type] = []
			stats[mod].ItemsWithExplicitTags[asn1_type].append(item_name)

def collect_extension_stats(structure_obj, structure_name, mod):
	"""Collect extension statistics for a structure."""
	if mod not in stats:
		stats[mod] = Stats()

	asn1_type = structure_obj.TYPE

	# Count extensions by ASN.1 type
	if asn1_type not in stats[mod].ExtensionCounts:
		stats[mod].ExtensionCounts[asn1_type] = 0
	stats[mod].ExtensionCounts[asn1_type] += 1

	# Track type names that have extensions
	if asn1_type not in stats[mod].TypesWithExtensions:
		stats[mod].TypesWithExtensions[asn1_type] = []
	stats[mod].TypesWithExtensions[asn1_type].append(structure_name)

	# Track extension values
	ext_value = structure_obj.get_ext()
	if asn1_type not in stats[mod].ExtensionValues:
		stats[mod].ExtensionValues[asn1_type] = []
	stats[mod].ExtensionValues[asn1_type].append(ext_value)

	# Track extension groups
	ext_group = structure_obj.get_ext_group()
	if asn1_type not in stats[mod].ExtensionGroups:
		stats[mod].ExtensionGroups[asn1_type] = []
	stats[mod].ExtensionGroups[asn1_type].append(ext_group)

	# Track extension identifiers
	ext_ident = structure_obj.get_ext_ident()
	if asn1_type not in stats[mod].ExtensionIdents:
		stats[mod].ExtensionIdents[asn1_type] = []
	stats[mod].ExtensionIdents[asn1_type].append(ext_ident)


def count_fields_in_structure(structure_obj, structure_name, mod):
	"""Count the number of fields in a structure (SEQUENCE, SET, CHOICE, etc.)."""
	original_obj = structure_obj

	# Handle SEQUENCE OF and SET OF - they have one "field" (the element type)
	if structure_obj.TYPE == "SEQUENCE OF" or structure_obj.TYPE == "SET OF":
		return 1, 0  # Return (total_fields, optional_fields)

	# For other types, count the actual fields
	field_count = 0
	optional_count = 0

	if structure_obj.get_ext() is not None:
		# Track extension statistics
		collect_extension_stats(structure_obj, structure_name, mod)

	# Track tag statistics for structures
	collect_tag_stats(structure_obj, structure_name, mod)

	if structure_obj._tag is not None:
		print(f"  {structure_name} ({structure_obj.TYPE}) has tag {structure_obj.get_tag()}")
		for tag in structure_obj.get_tag():
			print(f"    Tag {tag}")

	# Get the content of the structure
	if hasattr(structure_obj, '_cont') and structure_obj.get_cont() is not None and structure_obj.TYPE != "ENUMERATED" and structure_obj.TYPE != "INTEGER":
		content = structure_obj.get_cont()
		if content and isinstance(content, ASN1Dict):
			field_count = len(content)

			# Count optional fields for SEQUENCE and SET types only
			if structure_obj.TYPE in ["SEQUENCE", "SET"]:
				for field_name, field_obj in content.items():
					if field_obj.is_opt():
						optional_count += 1

			print(f"  {structure_name} ({structure_obj.TYPE}) has {field_count} fields, {optional_count} optional")

	return field_count, optional_count

def count_field_types_in_structure(structure_obj, mod):
	"""Count the types of fields within a structure (INTEGER, OCTET STRING, etc.)."""
	if not hasattr(structure_obj, '_cont') or structure_obj.get_cont() is None:
		return

	# Skip certain types that don't have meaningful field types to count
	if structure_obj.TYPE in ["ENUMERATED", "INTEGER"]:
		return

	content = structure_obj.get_cont()
	if structure_obj.TYPE != 'BIT STRING' and content and isinstance(content, ASN1Dict):
		for field_name, field_obj in content.items():
			field_type = field_obj.TYPE

			# Track tag statistics for fields
			collect_tag_stats(field_obj, field_name, mod)

			# Only count primitive/built-in types, not user-defined types
			# User-defined types are already counted in the main analysis loop
			primitive_types = {
				"INTEGER", "OCTET STRING", "BIT STRING", "BOOLEAN", "NULL",
				"REAL", "ENUMERATED", "UTF8String", "NumericString", "PrintableString",
				"T61String", "VideotexString", "IA5String", "UTCTime", "GeneralizedTime",
				"GraphicString", "VisibleString", "GeneralString", "UniversalString",
				"BMPString", "OBJECT IDENTIFIER", "RELATIVE-OID"
			}

			if field_type in primitive_types:
				if stats[mod].FieldCounts.get(field_type) is None:
					stats[mod].FieldCounts[field_type] = 0
				stats[mod].FieldCounts[field_type] += 1

				# Track constraints for this field
				constraints = field_obj.get_const()
				constraint_count = len(constraints)

				# Initialize constraint tracking for this field type
				if field_type not in stats[mod].ConstraintsPerField:
					stats[mod].ConstraintsPerField[field_type] = []
				stats[mod].ConstraintsPerField[field_type].append(constraint_count)

				if field_type not in stats[mod].ConstraintsPerType:
					stats[mod].ConstraintsPerType[field_type] = {}

				if constraint_count > 0:
					for c in constraints:
						constraint_type = c['type']

						# Count overall constraint types
						if constraint_type not in stats[mod].ConstraintCounts:
							stats[mod].ConstraintCounts[constraint_type] = 0
						stats[mod].ConstraintCounts[constraint_type] += 1

						# Count constraint types per ASN.1 type
						if constraint_type not in stats[mod].ConstraintsPerType[field_type]:
							stats[mod].ConstraintsPerType[field_type][constraint_type] = 0
						stats[mod].ConstraintsPerType[field_type][constraint_type] += 1

						# Print detailed constraint information
						if constraint_type == 'VAL':
							print(f"    Field {field_name} has value constraint {c['root']}")
						elif constraint_type == 'SIZE':
							print(f"    Field {field_name} has size constraint {c['root']}")
						elif constraint_type == 'TABLE':
							print(f"    Field {field_name} has table constraint")
						elif constraint_type == 'CONTAINING':
							print(f"    Field {field_name} has containing constraint {c['obj']}")
						elif constraint_type == 'ALPHABET':
							print(f"    Field {field_name} has alphabet constraint {c['root']}")
						else:
							print(f"    Field {field_name} has unknown constraint {constraint_type}")

				print(f"    Field {field_name} has primitive type {field_type} with {constraint_count} constraints")
			else:
				print(f"    Field {field_name} has user-defined type {field_type} (not counting again)")

			# If this field is itself a container type, recursively count its field types
			# But only if it's not a user-defined type (to avoid double counting)
			if field_type in ["SEQUENCE", "SET", "CHOICE", "SEQUENCE OF", "SET OF"]:
				# Check if this is a reference to a user-defined type
				if hasattr(field_obj, '_cache') and field_obj._cache and field_obj._cache.get('typeref'):
					# This is a reference to a user-defined type, don't recurse
					#count_field_types_in_structure(field_obj, mod)
					print(f"    Skipping recursion for user-defined type reference {field_name}")
				else:
					# This is an inline definition, recurse
					count_field_types_in_structure(field_obj, mod)

def analyze_type_dependencies(mod_dict, mod):
	"""Analyze type dependencies to build a dependency graph."""
	if mod not in stats:
		stats[mod] = Stats()

	# Add a dependencies tracking dictionary
	if not hasattr(stats[mod], 'dependencies'):
		stats[mod].dependencies = {}

	target_types = {"SEQUENCE", "SET", "SET OF", "SEQUENCE OF", "CHOICE"}

	if "_type_" in mod_dict:
		for structure_name in mod_dict["_type_"]:
			if type(mod_dict["_type_"]) is not dict:
				structure_obj = mod_dict[structure_name]
			else:
				structure_obj = mod_dict["_type_"][structure_name]

			# Count the type
			if stats[mod].FieldCounts.get(structure_obj.TYPE) is None:
				stats[mod].FieldCounts[structure_obj.TYPE] = 0
			stats[mod].FieldCounts[structure_obj.TYPE] += 1

			# Count field types within this structure
			count_field_types_in_structure(structure_obj, mod)

			# Only track dependencies and field counts for target types
			if structure_obj.TYPE in target_types:
				stats[mod].dependencies[structure_name] = {
					'type': structure_obj.TYPE,
					'depends_on': set()
				}

				# Count fields in this structure instance
				field_count, optional_count = count_fields_in_structure(structure_obj, structure_name, mod)

				# Store field count for this type
				if structure_obj.TYPE not in stats[mod].FieldsPerInstance:
					stats[mod].FieldsPerInstance[structure_obj.TYPE] = []
				stats[mod].FieldsPerInstance[structure_obj.TYPE].append(field_count)

				# Track optional fields for SEQUENCE and SET types only
				if structure_obj.TYPE in ["SEQUENCE", "SET"]:
					# Store optional field count
					if structure_obj.TYPE not in stats[mod].OptionalFieldsPerInstance:
						stats[mod].OptionalFieldsPerInstance[structure_obj.TYPE] = []
					stats[mod].OptionalFieldsPerInstance[structure_obj.TYPE].append(optional_count)

					# Store optional field ratio (avoid division by zero)
					if structure_obj.TYPE not in stats[mod].OptionalFieldRatios:
						stats[mod].OptionalFieldRatios[structure_obj.TYPE] = []
					ratio = optional_count / field_count if field_count > 0 else 0.0
					stats[mod].OptionalFieldRatios[structure_obj.TYPE].append(ratio)

				# Find what this type depends on
				find_type_dependencies(structure_obj, structure_name, mod, target_types)

def find_type_dependencies(structure_obj, structure_name, mod, target_types):
	"""Find what types this structure depends on."""
	original_obj = structure_obj

	# Handle SEQUENCE OF and SET OF
	while structure_obj.TYPE == "SEQUENCE OF" or structure_obj.TYPE == "SET OF":
		if structure_obj.TYPE == "SEQUENCE OF":
			structure_obj = structure_obj.get_cont()
		elif type(structure_obj._cont) != NoneType:
			structure_obj = structure_obj._cont
		else:
			structure_obj = structure_obj._cache['cont']

	# Analyze the contents
	if hasattr(structure_obj, '_cont') and structure_obj.get_cont() is not None and structure_obj.TYPE != "ENUMERATED" and structure_obj.TYPE != "INTEGER":
		for field_name, field_obj in structure_obj.get_cont().items():
			# Check if this field references another complex type
			optional = field_obj.is_opt()
			if hasattr(field_obj, '_cache') and field_obj._cache:
				ref_name = field_obj._cache.get('typeref')
				if ref_name and hasattr(ref_name, '_name') and hasattr(ref_name, 'TYPE'):
					if ref_name.TYPE in target_types:
						stats[mod].dependencies[structure_name]['depends_on'].add(ref_name._name)
						print(f"  {structure_name} depends on {ref_name._name}")
	else:
		print(f"  {structure_name} has no dependencies")

def calculate_nesting_levels(mod):
	"""Calculate nesting levels based on dependency graph."""
	if mod not in stats or not hasattr(stats[mod], 'dependencies'):
		return

	# Initialize nesting levels
	nesting_levels = {}
	dependencies = stats[mod].dependencies

	# Calculate nesting levels using topological sort approach
	def get_nesting_level(type_name, visited=None):
		if visited is None:
			visited = set()

		if type_name in visited:
			return 1  # Circular dependency, assign base level

		if type_name in nesting_levels:
			return nesting_levels[type_name]

		visited.add(type_name)

		max_dependency_level = 0
		if type_name in dependencies:
			for dep in dependencies[type_name]['depends_on']:
				dep_level = get_nesting_level(dep, visited.copy())
				max_dependency_level = max(max_dependency_level, dep_level)

		# This type's nesting level is one more than its deepest dependency
		level = max_dependency_level + 1
		nesting_levels[type_name] = level

		return level

	# Calculate levels for all types
	for type_name in dependencies:
		get_nesting_level(type_name)

	# Store in stats
	for type_name, type_info in dependencies.items():
		type_type = type_info['type']
		level = nesting_levels.get(type_name, 1)

		if type_type not in stats[mod].IndentLevels:
			stats[mod].IndentLevels[type_type] = []
		stats[mod].IndentLevels[type_type].append(level)

		print(f"Type {type_name} ({type_type}) assigned nesting level {level}")

def print_type_defs(mod_dict, mod, analyzed_types=None, indent_level=0):
	"""Print type definitions recursively, handling nested sequences while avoiding infinite loops."""
	# This function is now mainly for display purposes
	# The actual analysis is done in analyze_type_dependencies
	pass

def calculate_indent_levels(type_name: str, mod: str, current_indent_level: int):
	"""Calculate the indent levels for specific types only: SEQUENCE, SET, SET OF, SEQUENCE OF, CHOICE."""
	# Only process the target types
	target_types = {"SEQUENCE", "SET", "SET OF", "SEQUENCE OF", "CHOICE"}
	if type_name not in target_types:
		return

	if mod not in stats:
		stats[mod] = Stats()

	# Initialize the IndentLevels entry for this type if it doesn't exist
	if type_name not in stats[mod].IndentLevels:
		stats[mod].IndentLevels[type_name] = []

	# Add the current indentation level to the list of samples
	stats[mod].IndentLevels[type_name].append(current_indent_level)

	# Calculate statistics for this type
	indent_levels = stats[mod].IndentLevels[type_name]

	# Calculate statistics from all samples
	min_level = min(indent_levels)
	max_level = max(indent_levels)
	median_level = statistics.median(indent_levels)
	avg_level = statistics.mean(indent_levels)

	# Optional: print statistics for debugging
	print(f"Type {type_name} in module {mod}: current={current_indent_level}, min={min_level}, max={max_level}, median={median_level}, avg={avg_level:.2f}, samples={len(indent_levels)}")


def write_stats_to_csv(stats_dict, output_dir):
	"""Write the collected statistics to a CSV file with statistical summary."""
	output_path = Path(output_dir)
	output_path.mkdir(parents=True, exist_ok=True)

	# Write type counts CSV
	csv_file = output_path / "asn1_stats.csv"

	# First, collect all type counts across modules for statistics
	type_stats = {}
	for mod, stat in stats_dict.items():
		for type_name, count in stat.FieldCounts.items():
			if type_name not in type_stats:
				type_stats[type_name] = []
			type_stats[type_name].append((mod, count))

	# Calculate statistics for each type
	type_summary = {}
	for type_name, module_counts in type_stats.items():
		counts = [count for _, count in module_counts]
		min_count = min(counts)
		max_count = max(counts)
		median_count = statistics.median(counts)
		avg_count = statistics.mean(counts)
		total_count = sum(counts)

		# Find modules with min/max values
		min_modules = [mod for mod, count in module_counts if count == min_count]
		max_modules = [mod for mod, count in module_counts if count == max_count]

		type_summary[type_name] = {
			'min_count': min_count,
			'min_modules': ', '.join(min_modules),
			'max_count': max_count,
			'max_modules': ', '.join(max_modules),
			'median_count': median_count,
			'avg_count': round(avg_count, 2),
			'total_count': total_count,
			'total_modules': len(module_counts)
		}

	with open(csv_file, 'w', newline='', encoding='utf-8') as csvfile:
		writer = csv.writer(csvfile)

		# Write header
		writer.writerow([
			'Module', 'Type', 'Count',
			'Min_Count_Overall', 'Min_Modules',
			'Max_Count_Overall', 'Max_Modules',
			'Median_Count_Overall', 'Avg_Count_Overall',
			'Total_Count_Overall', 'Total_Modules_With_Type'
		])

		# Write data with statistics
		for mod, stat in stats_dict.items():
			for type_name, count in stat.FieldCounts.items():
				summary = type_summary[type_name]
				writer.writerow([
					mod, type_name, count,
					summary['min_count'], summary['min_modules'],
					summary['max_count'], summary['max_modules'],
					summary['median_count'], summary['avg_count'],
					summary['total_count'], summary['total_modules']
				])

	print(f"Statistics written to: {csv_file}")

	# Write indentation level statistics CSV
	indent_csv_file = output_path / "asn1_indent_stats.csv"
	target_types = {"SEQUENCE", "SET", "SET OF", "SEQUENCE OF", "CHOICE"}

	with open(indent_csv_file, 'w', newline='', encoding='utf-8') as csvfile:
		writer = csv.writer(csvfile)

		# Write header
		writer.writerow([
			'Module', 'Type', 'Min_Indent', 'Max_Indent', 'Median_Indent',
			'Avg_Indent', 'Total_Samples', 'All_Indent_Levels'
		])

		# Write indentation statistics
		for mod, stat in stats_dict.items():
			for type_name in target_types:
				if type_name in stat.IndentLevels and stat.IndentLevels[type_name]:
					indent_levels = stat.IndentLevels[type_name]
					min_indent = min(indent_levels)
					max_indent = max(indent_levels)
					median_indent = statistics.median(indent_levels)
					avg_indent = statistics.mean(indent_levels)
					total_samples = len(indent_levels)
					all_levels = ','.join(map(str, sorted(indent_levels)))

					writer.writerow([
						mod, type_name, min_indent, max_indent, median_indent,
						round(avg_indent, 2), total_samples, all_levels
					])

	print(f"Indentation statistics written to: {indent_csv_file}")

	# Write field count statistics CSV
	field_csv_file = output_path / "asn1_field_stats.csv"
	target_types = {"SEQUENCE", "SET", "SET OF", "SEQUENCE OF", "CHOICE"}

	with open(field_csv_file, 'w', newline='', encoding='utf-8') as csvfile:
		writer = csv.writer(csvfile)

		# Write header
		writer.writerow([
			'Module', 'Type', 'Min_Fields', 'Max_Fields', 'Median_Fields',
			'Avg_Fields', 'Total_Instances', 'All_Field_Counts'
		])

		# Write field count statistics
		for mod, stat in stats_dict.items():
			for type_name in target_types:
				if type_name in stat.FieldsPerInstance and stat.FieldsPerInstance[type_name]:
					field_counts = stat.FieldsPerInstance[type_name]
					min_fields = min(field_counts)
					max_fields = max(field_counts)
					median_fields = statistics.median(field_counts)
					avg_fields = statistics.mean(field_counts)
					total_instances = len(field_counts)
					all_counts = ','.join(map(str, sorted(field_counts)))

					writer.writerow([
						mod, type_name, min_fields, max_fields, median_fields,
						round(avg_fields, 2), total_instances, all_counts
					])

	print(f"Field count statistics written to: {field_csv_file}")

	# Write optional field statistics CSV
	optional_csv_file = output_path / "asn1_optional_stats.csv"
	optional_target_types = ["SEQUENCE", "SET"]

	with open(optional_csv_file, 'w', newline='', encoding='utf-8') as csvfile:
		writer = csv.writer(csvfile)

		# Write header
		writer.writerow([
			'Module', 'Type', 'Min_Optional_Fields', 'Max_Optional_Fields', 'Median_Optional_Fields',
			'Avg_Optional_Fields', 'Min_Optional_Ratio', 'Max_Optional_Ratio', 'Median_Optional_Ratio',
			'Avg_Optional_Ratio', 'Total_Instances', 'All_Optional_Counts', 'All_Optional_Ratios'
		])

		# Write optional field statistics
		for mod, stat in stats_dict.items():
			for type_name in optional_target_types:
				if type_name in stat.OptionalFieldsPerInstance and stat.OptionalFieldsPerInstance[type_name]:
					optional_counts = stat.OptionalFieldsPerInstance[type_name]
					optional_ratios = stat.OptionalFieldRatios[type_name]

					min_optional = min(optional_counts)
					max_optional = max(optional_counts)
					median_optional = statistics.median(optional_counts)
					avg_optional = statistics.mean(optional_counts)
					total_instances = len(optional_counts)

					min_ratio = min(optional_ratios)
					max_ratio = max(optional_ratios)
					median_ratio = statistics.median(optional_ratios)
					avg_ratio = statistics.mean(optional_ratios)

					all_counts = ','.join(map(str, sorted(optional_counts)))
					all_ratios = ','.join([str(round(r, 3)) for r in sorted(optional_ratios)])

					writer.writerow([
						mod, type_name, min_optional, max_optional, median_optional,
						round(avg_optional, 2), round(min_ratio, 3), round(max_ratio, 3),
						round(median_ratio, 3), round(avg_ratio, 3), total_instances,
						all_counts, all_ratios
					])

	print(f"Optional field statistics written to: {optional_csv_file}")

	# Write comprehensive constraint statistics CSV
	constraint_csv_file = output_path / "asn1_constraint_stats.csv"

	with open(constraint_csv_file, 'w', newline='', encoding='utf-8') as csvfile:
		writer = csv.writer(csvfile)

		# Write header
		writer.writerow([
			'Module', 'ASN1_Type', 'Constraint_Type', 'Constraint_Count',
			'Min_Constraints_Per_Field', 'Max_Constraints_Per_Field', 'Median_Constraints_Per_Field',
			'Avg_Constraints_Per_Field', 'Total_Fields_Of_This_Type', 'Total_Constraint_Type_Count',
			'All_Constraint_Counts_Per_Field'
		])

		# Process each module
		for mod, stat in stats_dict.items():
			# First, write rows for each ASN1_Type + Constraint_Type combination
			for asn1_type, constraint_types in stat.ConstraintsPerType.items():
				for constraint_type, constraint_count in constraint_types.items():
					# Get field-level statistics for this ASN1 type
					field_constraints = stat.ConstraintsPerField.get(asn1_type, [])
					if field_constraints:
						min_constraints = min(field_constraints)
						max_constraints = max(field_constraints)
						median_constraints = statistics.median(field_constraints)
						avg_constraints = statistics.mean(field_constraints)
						total_fields = len(field_constraints)
						all_counts = ','.join(map(str, sorted(field_constraints)))
					else:
						min_constraints = max_constraints = median_constraints = avg_constraints = 0
						total_fields = 0
						all_counts = ""

					# Get total count for this constraint type across all ASN1 types
					total_constraint_count = stat.ConstraintCounts.get(constraint_type, 0)

					writer.writerow([
						mod, asn1_type, constraint_type, constraint_count,
						min_constraints, max_constraints, median_constraints,
						round(avg_constraints, 2), total_fields, total_constraint_count,
						all_counts
					])

			# Also write rows for ASN1 types that have no constraints (for completeness)
			for asn1_type, field_constraints in stat.ConstraintsPerField.items():
				if asn1_type not in stat.ConstraintsPerType:
					min_constraints = min(field_constraints)
					max_constraints = max(field_constraints)
					median_constraints = statistics.median(field_constraints)
					avg_constraints = statistics.mean(field_constraints)
					total_fields = len(field_constraints)
					all_counts = ','.join(map(str, sorted(field_constraints)))

					writer.writerow([
						mod, asn1_type, "NONE", 0,
						min_constraints, max_constraints, median_constraints,
						round(avg_constraints, 2), total_fields, 0,
						all_counts
					])

	print(f"Comprehensive constraint statistics written to: {constraint_csv_file}")

def write_extension_stats_to_csv(stats_dict, output_dir):
	"""Write extension statistics to a CSV file."""
	output_path = Path(output_dir)
	output_path.mkdir(parents=True, exist_ok=True)

	extension_csv_file = output_path / "asn1_extension_stats.csv"

	with open(extension_csv_file, 'w', newline='', encoding='utf-8') as csvfile:
		writer = csv.writer(csvfile)

		# Write header
		writer.writerow([
			'Module', 'ASN1_Type', 'Extension_Count', 'Type_Names_With_Extensions',
			'Extension_Values', 'Extension_Groups', 'Extension_Identifiers',
			'Unique_Extension_Values', 'Unique_Extension_Groups', 'Unique_Extension_Identifiers'
		])

		# Write extension statistics
		for mod, stat in stats_dict.items():
			# Process each ASN.1 type that has extensions
			for asn1_type in stat.ExtensionCounts:
				extension_count = stat.ExtensionCounts[asn1_type]
				type_names = ','.join(stat.TypesWithExtensions.get(asn1_type, []))

				# Get extension values, groups, and identifiers
				ext_values = stat.ExtensionValues.get(asn1_type, [])
				ext_groups = stat.ExtensionGroups.get(asn1_type, [])
				ext_idents = stat.ExtensionIdents.get(asn1_type, [])

				# Convert None values to empty strings for CSV
				ext_values_str = ','.join([str(v) if v is not None else 'None' for v in ext_values])
				ext_groups_str = ','.join([str(g) if g is not None else 'None' for g in ext_groups])
				ext_idents_str = ','.join([str(i) if i is not None else 'None' for i in ext_idents])

				# Get unique values
				unique_ext_values = list(set(str(v) if v is not None else 'None' for v in ext_values))
				unique_ext_groups = list(set(str(g) if g is not None else 'None' for g in ext_groups))
				unique_ext_idents = list(set(str(i) if i is not None else 'None' for i in ext_idents))

				unique_ext_values_str = ','.join(unique_ext_values)
				unique_ext_groups_str = ','.join(unique_ext_groups)
				unique_ext_idents_str = ','.join(unique_ext_idents)

				writer.writerow([
					mod, asn1_type, extension_count, type_names,
					ext_values_str, ext_groups_str, ext_idents_str,
					unique_ext_values_str, unique_ext_groups_str, unique_ext_idents_str
				])

	print(f"Extension statistics written to: {extension_csv_file}")

def write_tag_stats_to_csv(stats_dict, output_dir):
	"""Write tag statistics to CSV files."""
	output_path = Path(output_dir)
	output_path.mkdir(parents=True, exist_ok=True)

	# Write overall tag statistics CSV
	tag_csv_file = output_path / "asn1_tag_stats.csv"

	with open(tag_csv_file, 'w', newline='', encoding='utf-8') as csvfile:
		writer = csv.writer(csvfile)

		# Write header
		writer.writerow([
			'Module', 'ASN1_Type', 'Total_Tags', 'Implicit_Tags', 'Explicit_Tags',
			'Items_With_Tags', 'Items_With_Implicit_Tags', 'Items_With_Explicit_Tags',
			'Unique_Tag_Values', 'Implicit_Tag_Ratio', 'Explicit_Tag_Ratio'
		])

		# Write tag statistics
		for mod, stat in stats_dict.items():
			# Get all ASN.1 types that have any kind of tags
			all_tagged_types = set()
			all_tagged_types.update(stat.TagCounts.keys())
			all_tagged_types.update(stat.ImplicitTagCounts.keys())
			all_tagged_types.update(stat.ExplicitTagCounts.keys())

			for asn1_type in all_tagged_types:
				total_tags = stat.TagCounts.get(asn1_type, 0)
				implicit_tags = stat.ImplicitTagCounts.get(asn1_type, 0)
				explicit_tags = stat.ExplicitTagCounts.get(asn1_type, 0)

				# Get item names
				items_with_tags = ','.join(stat.ItemsWithTags.get(asn1_type, []))
				items_with_implicit = ','.join(stat.ItemsWithImplicitTags.get(asn1_type, []))
				items_with_explicit = ','.join(stat.ItemsWithExplicitTags.get(asn1_type, []))

				# Get unique tag values
				tag_values = stat.TagValues.get(asn1_type, [])
				unique_tag_values = list(set(str(v) for v in tag_values))
				unique_tag_values_str = ','.join(unique_tag_values)

				# Calculate ratios
				implicit_ratio = implicit_tags / total_tags if total_tags > 0 else 0.0
				explicit_ratio = explicit_tags / total_tags if total_tags > 0 else 0.0

				writer.writerow([
					mod, asn1_type, total_tags, implicit_tags, explicit_tags,
					items_with_tags, items_with_implicit, items_with_explicit,
					unique_tag_values_str, round(implicit_ratio, 3), round(explicit_ratio, 3)
				])

	print(f"Tag statistics written to: {tag_csv_file}")

@click.command()
@click.argument("spec_folder", type=click.Path(exists=True))
@click.argument("output-dir", type=click.Path())
def main(spec_folder, output_dir):
	"""Analyze an ASN.1 specification folder and give stats about the types and structures that exist within all specs of that folder."""
	analyze_asn1_spec(spec_folder, output_dir)

	print("Done Analyzing ASN.1 specifications.")
	print("Stats collected:")
	for mod, stat in stats.items():
		print(f"Module: {mod}")
		for type_name, count in stat.FieldCounts.items():
			print(f"  {type_name}: {count} occurrences")
		print()

	# Display indentation level statistics
	print("Indentation Level Statistics for Target Types:")
	target_types = {"SEQUENCE", "SET", "SET OF", "SEQUENCE OF", "CHOICE"}
	for mod, stat in stats.items():
		print(f"Module: {mod}")
		for type_name in target_types:
			if type_name in stat.IndentLevels and stat.IndentLevels[type_name]:
				indent_levels = stat.IndentLevels[type_name]
				min_indent = min(indent_levels)
				max_indent = max(indent_levels)
				median_indent = statistics.median(indent_levels)
				avg_indent = statistics.mean(indent_levels)
				total_samples = len(indent_levels)

				print(f"  {type_name}:")
				print(f"    Min nesting level: {min_indent}")
				print(f"    Max nesting level: {max_indent}")
				print(f"    Median nesting level: {median_indent}")
				print(f"    Average nesting level: {avg_indent:.2f}")
				print(f"    Total samples: {total_samples}")
				print(f"    All levels: {sorted(indent_levels)}")
		print()

	# Display field count statistics
	print("Field Count Statistics for Target Types:")
	for mod, stat in stats.items():
		print(f"Module: {mod}")
		for type_name in target_types:
			if type_name in stat.FieldsPerInstance and stat.FieldsPerInstance[type_name]:
				field_counts = stat.FieldsPerInstance[type_name]
				min_fields = min(field_counts)
				max_fields = max(field_counts)
				median_fields = statistics.median(field_counts)
				avg_fields = statistics.mean(field_counts)
				total_instances = len(field_counts)

				print(f"  {type_name}:")
				print(f"    Min fields: {min_fields}")
				print(f"    Max fields: {max_fields}")
				print(f"    Median fields: {median_fields}")
				print(f"    Average fields: {avg_fields:.2f}")
				print(f"    Total instances: {total_instances}")
				print(f"    All field counts: {sorted(field_counts)}")
		print()

	# Display optional field statistics for SEQUENCE and SET types
	print("Optional Field Statistics for SEQUENCE and SET Types:")
	optional_target_types = ["SEQUENCE", "SET"]
	for mod, stat in stats.items():
		print(f"Module: {mod}")
		for type_name in optional_target_types:
			if type_name in stat.OptionalFieldsPerInstance and stat.OptionalFieldsPerInstance[type_name]:
				optional_counts = stat.OptionalFieldsPerInstance[type_name]
				optional_ratios = stat.OptionalFieldRatios[type_name]

				min_optional = min(optional_counts)
				max_optional = max(optional_counts)
				median_optional = statistics.median(optional_counts)
				avg_optional = statistics.mean(optional_counts)
				total_instances = len(optional_counts)

				min_ratio = min(optional_ratios)
				max_ratio = max(optional_ratios)
				median_ratio = statistics.median(optional_ratios)
				avg_ratio = statistics.mean(optional_ratios)

				print(f"  {type_name}:")
				print(f"    Optional Fields - Min: {min_optional}, Max: {max_optional}, Median: {median_optional}, Avg: {avg_optional:.2f}")
				print(f"    Optional Ratios - Min: {min_ratio:.2f}, Max: {max_ratio:.2f}, Median: {median_ratio:.2f}, Avg: {avg_ratio:.2f}")
				print(f"    Total instances: {total_instances}")
				print(f"    All optional counts: {sorted(optional_counts)}")
				print(f"    All optional ratios: {sorted([round(r, 2) for r in optional_ratios])}")
		print()

	# Display constraint statistics
	print("Constraint Statistics:")
	for mod, stat in stats.items():
		print(f"Module: {mod}")

		# Overall constraint type counts
		if stat.ConstraintCounts:
			print(f"  Overall Constraint Types:")
			for constraint_type, count in stat.ConstraintCounts.items():
				print(f"    {constraint_type}: {count}")

		# Constraints per field type
		if stat.ConstraintsPerField:
			print(f"  Constraints per Field Type:")
			for field_type, constraint_counts in stat.ConstraintsPerField.items():
				if constraint_counts:
					min_constraints = min(constraint_counts)
					max_constraints = max(constraint_counts)
					median_constraints = statistics.median(constraint_counts)
					avg_constraints = statistics.mean(constraint_counts)
					total_fields = len(constraint_counts)

					print(f"    {field_type}: min={min_constraints}, max={max_constraints}, median={median_constraints}, avg={avg_constraints:.2f}, total_fields={total_fields}")

		# Constraint types per ASN.1 type
		if stat.ConstraintsPerType:
			print(f"  Constraint Types per ASN.1 Type:")
			for asn1_type, constraint_types in stat.ConstraintsPerType.items():
				if constraint_types:
					print(f"    {asn1_type}:")
					for constraint_type, count in constraint_types.items():
						print(f"      {constraint_type}: {count}")
		print()

	# Display extension statistics
	print("Extension Statistics:")
	for mod, stat in stats.items():
		print(f"Module: {mod}")

		if stat.ExtensionCounts:
			print(f"  Extension Counts by ASN.1 Type:")
			for asn1_type, count in stat.ExtensionCounts.items():
				print(f"    {asn1_type}: {count} types with extensions")

				# Show type names with extensions
				if asn1_type in stat.TypesWithExtensions:
					type_names = stat.TypesWithExtensions[asn1_type]
					print(f"      Type names: {', '.join(type_names)}")

				# Show unique extension values
				if asn1_type in stat.ExtensionValues:
					ext_values = stat.ExtensionValues[asn1_type]
					unique_values = list(set(str(v) if v is not None else 'None' for v in ext_values))
					print(f"      Unique extension values: {', '.join(unique_values)}")

				# Show unique extension groups
				if asn1_type in stat.ExtensionGroups:
					ext_groups = stat.ExtensionGroups[asn1_type]
					unique_groups = list(set(str(g) if g is not None else 'None' for g in ext_groups))
					print(f"      Unique extension groups: {', '.join(unique_groups)}")

				# Show unique extension identifiers
				if asn1_type in stat.ExtensionIdents:
					ext_idents = stat.ExtensionIdents[asn1_type]
					unique_idents = list(set(str(i) if i is not None else 'None' for i in ext_idents))
					print(f"      Unique extension identifiers: {', '.join(unique_idents)}")
		else:
			print(f"  No extensions found in this module")
		print()

	# Display tag statistics
	print("Tag Statistics:")
	for mod, stat in stats.items():
		print(f"Module: {mod}")

		# Check if there are any tag statistics
		has_tags = any([
			stat.TagCounts,
			stat.ImplicitTagCounts,
			stat.ExplicitTagCounts
		])

		if has_tags:
			print(f"  Tag Counts by ASN.1 Type:")

			# Get all ASN.1 types that have any kind of tags
			all_tagged_types = set()
			all_tagged_types.update(stat.TagCounts.keys())
			all_tagged_types.update(stat.ImplicitTagCounts.keys())
			all_tagged_types.update(stat.ExplicitTagCounts.keys())

			for asn1_type in all_tagged_types:
				total_tags = stat.TagCounts.get(asn1_type, 0)
				implicit_tags = stat.ImplicitTagCounts.get(asn1_type, 0)
				explicit_tags = stat.ExplicitTagCounts.get(asn1_type, 0)

				print(f"    {asn1_type}: {total_tags} total tags ({implicit_tags} implicit, {explicit_tags} explicit)")

				# Show item names with tags
				if asn1_type in stat.ItemsWithTags:
					item_names = stat.ItemsWithTags[asn1_type]
					print(f"      Items with tags: {', '.join(item_names)}")

				# Show items with implicit tags
				if asn1_type in stat.ItemsWithImplicitTags:
					implicit_items = stat.ItemsWithImplicitTags[asn1_type]
					print(f"      Items with implicit tags: {', '.join(implicit_items)}")

				# Show items with explicit tags
				if asn1_type in stat.ItemsWithExplicitTags:
					explicit_items = stat.ItemsWithExplicitTags[asn1_type]
					print(f"      Items with explicit tags: {', '.join(explicit_items)}")

				# Show unique tag values
				if asn1_type in stat.TagValues:
					tag_values = stat.TagValues[asn1_type]
					unique_values = list(set(str(v) for v in tag_values))
					print(f"      Unique tag values: {', '.join(unique_values)}")

				# Show ratios
				if total_tags > 0:
					implicit_ratio = implicit_tags / total_tags * 100
					explicit_ratio = explicit_tags / total_tags * 100
					print(f"      Tag ratios: {implicit_ratio:.1f}% implicit, {explicit_ratio:.1f}% explicit")
		else:
			print(f"  No tags found in this module")
		print()

	# Write stats to CSV file
	write_stats_to_csv(stats, output_dir)

	# Write extension stats to CSV file
	write_extension_stats_to_csv(stats, output_dir)

	# Write tag stats to CSV file
	write_tag_stats_to_csv(stats, output_dir)

	# Write comprehensive summary CSV
	write_comprehensive_summary_csv(stats, output_dir)

	# Write global summary CSV
	write_global_summary_csv(stats, output_dir)

	# Generate and write summary report
	generate_summary_report(stats, output_dir)

if __name__ == "__main__":
	main()