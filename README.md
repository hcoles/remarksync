# remarksync

A minimal tool for transferring files to and from a reMarkable 2 tablet using its USB web interface (`http://10.11.99.1/`).

## Install from source

```
cargo install --path .
```

This installs `remarksync` to `~/.cargo/bin`.

## Usage

Connect the tablet by USB with the web interface enabled, then:

```
remarksync                    # download all documents (PDF and .rmdoc) into the current directory, skipping existing files
remarksync --list             # list document names
remarksync --fetch <name>     # download one document, overwriting local copies
remarksync --send <file>      # upload a .pdf, .epub or .rmdoc file to the tablet
```

## Limitations

Documents are saved by name. If several documents have the same name, only one copy is downloaded.
