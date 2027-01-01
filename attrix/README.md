# attrix

Reads the words of a macro's attributes into structs.

A derive or attribute macro says which words its attribute takes by writing a struct: each field is
a word, and its type is what the word holds. attrix reads the attribute into that struct, collects
every fault with its place, and writes a value back as an attribute. Structs can be flattened into
one another, and two that share a word do not compile.

It is under construction, and nothing is released yet.

## Minimum supported Rust version

1.87. A major version of `syn` is a major version of attrix, which re-exports it.

## License

MIT or Apache-2.0, at your option.
