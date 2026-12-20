# NIST ACVP sample vectors

Source files from the [NIST ACVP Server repository](https://github.com/usnistgov/ACVP-Server/tree/master/gen-val/json-files) retrieved for the P1 build.

* [Key generation](https://raw.githubusercontent.com/usnistgov/ACVP-Server/master/gen-val/json-files/ML-KEM-keyGen-FIPS203/internalProjection.json)
* [Encapsulation, decapsulation and key checks](https://raw.githubusercontent.com/usnistgov/ACVP-Server/master/gen-val/json-files/ML-KEM-encapDecap-FIPS203/internalProjection.json)

The import selects all ML-KEM-768 cases. Each line records the operation, original tcId and the fields listed in scripts/import_vectors.py. Hex is lowercase. Modified ciphertext cases compare the expected shared secret. Key checks compare the expected Boolean.

To reproduce the fixture, save the linked files as keyGen.json and encapDecap.json in the workspace root and run `python3 scripts/import_vectors.py`. SHA-256 checks in the importer pin the original input bytes and reject upstream changes. The tests read the committed fixture offline. These sample vectors do not constitute NIST validation.
