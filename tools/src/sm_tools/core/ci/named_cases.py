import re
from typing import Final
lazy from collections.abc import Iterator

from standards_rust.rules.sources import node_text, predicates
from standards_rust.rules.use_paths import path_of
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
lazy from checks.base.schema import FrozenTomlValue
lazy from std.collections import OrderedSequence
lazy from tree_sitter import Node

RULE: Final = "named case"
STORAGE: Final = "name the cases of stored Boolean data"
OBSERVATION: Final = "encode the named case directly, and send numeric conversions of counts to Observation::quantity"
INTEGER: Final = re.compile(r"[ui](?:8|16|32|64|128|size)")
ENCODERS: Final = ("Observation::encoded", "Observation::unframed")
WIRE: Final = "use named cases in the Serde representation and its readers"
PRIMITIVES: Final = FrozenOrderedSet((
    "bool",
    "core::primitive::bool",
    "std::primitive::bool",
))
TYPE_CONTAINERS: Final = FrozenOrderedSet((
    "bracketed_type",
    "generic_type",
    "pointer_type",
    "reference_type",
    "tuple_type",
    "type_arguments",
))
SERDE_CONVERSIONS: Final = FrozenOrderedSet(("from", "try_from", "into"))
BOOLEAN_TYPE_TEXT: Final = re.compile(
    r"(?<![\w:])(?:(?:::)?\s*(?:core|std)\s*::\s*primitive\s*::\s*)?(?:r#)?bool\b"
)


def stored_type(node: Node) -> bool:
    parent = node.parent
    if parent is None:
        return False
    match parent.type:
        case "ordered_field_declaration_list":
            return True
        case "array_type":
            return parent.child_by_field_name("element") == node
        case "field_declaration" | "const_item" | "static_item" | "type_item":
            return parent.child_by_field_name("type") == node
        case kind if kind in TYPE_CONTAINERS:
            return stored_type(parent)
        case _:
            return False


def attribute_boolean(name: str, arguments: Node) -> bool:
    if name not in {"serde", "cfg_attr"}:
        return False
    return any(
        boolean_conversion(
            name, FrozenList(token for token in group if not token.is_extra)
        )
        for group in predicates(arguments)
    )


def boolean_conversion(name: str, tokens: OrderedSequence[Node]) -> bool:
    match name, tokens:
        case "cfg_attr", (attribute, nested) if nested.type == "token_tree":
            return attribute_boolean(path_of(attribute), nested)
        case "serde", (key, equals, value):
            return (
                path_of(key) in SERDE_CONVERSIONS
                and equals.type == "="
                and value.type in {"string_literal", "raw_string_literal"}
                and BOOLEAN_TYPE_TEXT.search(node_text(value)) is not None
            )
        case _:
            return False


def boolean_receiver(receiver: Node) -> bool:
    match receiver.type:
        case "bracketed_type":
            return any(
                path_of(part) in PRIMITIVES
                or (
                    part.type == "qualified_type"
                    and (target := part.child_by_field_name("type")) is not None
                    and path_of(target) in PRIMITIVES
                )
                for part in receiver.named_children
            )
        case _:
            return path_of(receiver) in PRIMITIVES


def numeric_observation(node: Node) -> bool:
    function = node.child_by_field_name("function")
    if function is None or not path_of(function).endswith(ENCODERS):
        return False
    args = node.child_by_field_name("arguments")
    return args is not None and numeric_argument(args)


def numeric_argument(args: Node) -> bool:
    value = next(
        (part for part in reversed(args.named_children) if not part.is_extra),
        None,
    )
    if value is None:
        return False
    if value.type in {"reference_expression", "parenthesized_expression"}:
        return numeric_argument(value)
    if value.type == "type_cast_expression":
        target = value.child_by_field_name("type")
        return (
            target is not None
            and INTEGER.fullmatch(path_of(target)) is not None
        )
    if value.type != "call_expression":
        return False
    convert = value.child_by_field_name("function")
    return convert is not None and integer_from(path_of(convert))


def integer_from(method_name: str) -> bool:
    kind, _, method = method_name.rpartition("::")
    return method == "from" and INTEGER.fullmatch(kind) is not None


def rust_finding(node: Node) -> str | None:
    match node.type:
        case "call_expression" if numeric_observation(node):
            return OBSERVATION
        case "primitive_type" | "scoped_type_identifier" if path_of(
            node
        ) in PRIMITIVES and stored_type(node):
            return STORAGE
        case "array_expression" if any(
            child.type == "boolean_literal" for child in node.named_children
        ):
            return STORAGE
        case "attribute" if (
            (arguments := node.child_by_field_name("arguments")) is not None
            and (name := next(iter(node.named_children), None)) is not None
            and attribute_boolean(path_of(name), arguments)
        ):
            return WIRE
        case "scoped_identifier" if (
            (name := node.child_by_field_name("name")) is not None
            and path_of(name) in {"deserialize", "serialize"}
            and (receiver := node.child_by_field_name("path")) is not None
            and boolean_receiver(receiver)
        ):
            return WIRE
        case _:
            return None


def boolean_values(value: FrozenTomlValue, *, key: str = "") -> Iterator[str]:
    match value:
        case bool():
            yield key
        case FrozenOrderedDict():
            for name, entry in value.items():
                yield from boolean_values(
                    entry, key=f"{key}.{name}" if key else name
                )
        case FrozenList():
            for index, item in enumerate(value):
                yield from boolean_values(item, key=f"{key}[{index}]")
        case _:
            pass
