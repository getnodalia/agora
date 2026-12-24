-- Key packages now come in more than one MLS ciphersuite: 1 is the classical suite every device
-- has always used, 0x004E the post-quantum hybrid one. Every package already stored is classical.
ALTER TABLE key_packages ADD COLUMN suite INTEGER NOT NULL DEFAULT 1;
CREATE INDEX key_packages_suite ON key_packages(device_key, suite, id);
