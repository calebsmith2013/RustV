# Certificate and key types

[The public host interface](lib.rv) brings together [server names](server.rv),
[DER containers](containers.rv), [algorithm identifiers](alg_id.rv)
and [PEM readers](bundle.rv). Loading a certificate preserves its bytes.
The TLS verifier decides whether to accept it.

Run `python3 tools/contracts.py stdlib.pki_names stdlib.pki_pem stdlib.pki_types --stage 2`
to exercise name handling, key formats and streaming input.
