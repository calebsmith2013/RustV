# AWS-LC provider

[The RustV adapter](lib.rv) exports the declarations used by the TLS
provider. [The preparation tool](../../tools/prepare_aws_lc.py) checks the
pinned native sources before generating build inputs. Keep the archive,
[configuration](configuration.txt) and [notices](NOTICE.txt) together.

Run `python3 tests/sdk/vendor_sources.py` to check the archive and
`python3 tools/contracts.py stdlib.aws_lc stdlib.aws_lc_build --stage 2`
to exercise the adapter and the build recipe.
