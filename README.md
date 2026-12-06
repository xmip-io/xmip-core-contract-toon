# xmip-core-contract-toon

TOON (Token-Oriented Object Notation) content contract: well-formed always, conforming to a bound JSON Schema, the schema language of JSON (JavaScript Object Notation), when a Location names one. A technology of [xmip-core-contract](https://github.com/xmip-io/xmip-core-contract).

## The declaration

`src/declaration.rs`: `SETTINGS`, `reference`, the path of the JSON Schema
documents are held to, and `NAME`, `toon`, the word a Validate step's
`format` names it by ([Adding a
contract](../doc/adding-a-contract.md#the-declaration)).

## Verification

The included workflow is manual-only and calls the versioned shared workflow at
`xmip-io/.github@v1`.
