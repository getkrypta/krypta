import sodium from "libsodium-wrappers-sumo";

const POW_MEMORY_BYTES = 19_456 * 1024;
const POW_PASSES = 2;
const POW_CHALLENGE_BYTES = 16;
const POW_HASH_BITS = 256;

/**
 * One attempt at a signup puzzle: Argon2id version 0x13, 19456 KiB, 2 passes,
 * 1 lane, 32-byte output. The password is the number as 8 bytes, most
 * significant first; the salt is the challenge's 16 bytes.
 */
export function powHash(challengeBase64: string, number: number): Uint8Array {
  const challenge = sodium.from_base64(challengeBase64);
  if (challenge.length !== POW_CHALLENGE_BYTES) throw new Error("invalid input");
  const input = new Uint8Array(8);
  new DataView(input.buffer).setBigUint64(0, BigInt(number), false);
  return sodium.crypto_pwhash(
    32,
    input,
    challenge,
    POW_PASSES,
    POW_MEMORY_BYTES,
    sodium.crypto_pwhash_ALG_ARGON2ID13,
  );
}

/** Zero bits before the first one bit, from the top bit of byte 0. */
export function leadingZeroBits(hash: Uint8Array): number {
  const bits = Array.from(hash, (byte) => byte.toString(2).padStart(8, "0")).join("");
  const first = bits.indexOf("1");
  return first === -1 ? bits.length : first;
}

/** The check the API makes on an answer. */
export function verifyPow(challengeBase64: string, difficulty: number, number: number): boolean {
  return leadingZeroBits(powHash(challengeBase64, number)) >= difficulty;
}

/** The smallest answer in `start` up to but not including `start + tries`, or null. */
export function solvePow(
  challengeBase64: string,
  difficulty: number,
  start: number,
  tries: number,
): number | null {
  if (sodium.from_base64(challengeBase64).length !== POW_CHALLENGE_BYTES) {
    throw new Error("invalid input");
  }
  if (difficulty > POW_HASH_BITS) throw new Error("invalid input");
  for (let number = start; number < start + tries; number++) {
    if (verifyPow(challengeBase64, difficulty, number)) return number;
  }
  return null;
}
