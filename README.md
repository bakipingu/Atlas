# atlas

atlas is free software: you can use, study, share, and modify it under the
terms of the [GNU Affero General Public License](LICENSE), version 3 or later.

See a codebase from the terminal: where the code is, which languages it's
in, which files are hotspots, and who wrote what.

## Build

You need a recent stable [Rust toolchain](https://rustup.rs). `git` is
optional, but the history views need it.

```sh
cargo build --release
./target/release/atlas
```

## Install

```sh
cargo install --path .
```

## Usage

```sh
atlas                 # current directory
atlas ~/code/project
```

## License

Copyright (c) 2026 Brandon "bakipingu" Saw Yew Lon \<brandonsawyewlon@gmail.com\>

This program is free software: you can redistribute it and/or modify it under
the terms of the GNU Affero General Public License as published by the Free
Software Foundation, either version 3 of the License, or (at your option) any
later version.

This program is distributed in the hope that it will be useful, but WITHOUT
ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS
FOR A PARTICULAR PURPOSE. See the [GNU Affero General Public License](LICENSE)
for more details.
