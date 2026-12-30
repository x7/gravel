use std::slice;

use aes::Aes128;
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, generic_array::GenericArray};
use rand::rngs::OsRng;
use rsa::pkcs8::EncodePublicKey;
use rsa::{Pkcs1v15Encrypt, RsaPrivateKey};
use sha1::{Digest, Sha1};

pub struct ServerKey {
    private: RsaPrivateKey,
    pub public_der: Vec<u8>,
}

impl ServerKey {
    pub fn generate() -> Self {
        let private = RsaPrivateKey::new(&mut OsRng, 1024).expect("could not create the login key");
        let public = private.to_public_key().to_public_key_der().unwrap();

        ServerKey {
            private,
            public_der: public.into_vec(),
        }
    }

    pub fn decrypt(&self, data: &[u8]) -> Option<Vec<u8>> {
        self.private.decrypt_blinded(&mut OsRng, Pkcs1v15Encrypt, data).ok()
    }
}

pub struct Encryptor(cfb8::Encryptor<Aes128>);
pub struct Decryptor(cfb8::Decryptor<Aes128>);

pub fn ciphers(secret: &[u8; 16]) -> (Encryptor, Decryptor) {
    let encryptor = cfb8::Encryptor::new(secret.into(), secret.into());
    let decryptor = cfb8::Decryptor::new(secret.into(), secret.into());

    (Encryptor(encryptor), Decryptor(decryptor))
}

impl Encryptor {
    pub fn apply(&mut self, data: &mut [u8]) {
        for byte in data.iter_mut().map(slice::from_mut) {
            self.0.encrypt_block_mut(GenericArray::from_mut_slice(byte));
        }
    }
}

impl Decryptor {
    pub fn apply(&mut self, data: &mut [u8]) {
        for byte in data.iter_mut().map(slice::from_mut) {
            self.0.decrypt_block_mut(GenericArray::from_mut_slice(byte));
        }
    }
}

pub fn session_hash(parts: &[&[u8]]) -> String {
    let mut hasher = Sha1::new();
    parts.iter().for_each(|part| hasher.update(part));

    signed_hex(hasher.finalize().into())
}

fn signed_hex(mut digest: [u8; 20]) -> String {
    let negative = digest[0] & 0x80 != 0;
    if negative {
        let mut carry = true;
        for byte in digest.iter_mut().rev() {
            let (value, overflow) = (!*byte).overflowing_add(carry as u8);
            *byte = value;
            carry = overflow;
        }
    }

    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    let sign = match negative {
        true => "-",
        false => "",
    };

    format!("{sign}{}", hex.trim_start_matches('0'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_like_the_client() {
        assert_eq!(session_hash(&[b"Notch"]), "4ed1f46bbe04bc756bcb17c0c7ce3e4632f06a48");
        assert_eq!(session_hash(&[b"jeb_"]), "-7c9d5b0044c130109a5d7b5fb5c317c02b4e28c1");
        assert_eq!(session_hash(&[b"simon"]), "88e16a1019277b15d58faf0541e11910eb756f6");
    }

    #[test]
    fn ciphers_undo_each_other() {
        let (mut encryptor, mut decryptor) = ciphers(b"0123456789abcdef");
        let mut data = b"some packet bytes".to_vec();
        encryptor.apply(&mut data);
        assert_ne!(data, b"some packet bytes");
        decryptor.apply(&mut data);

        assert_eq!(data, b"some packet bytes");
    }
}
