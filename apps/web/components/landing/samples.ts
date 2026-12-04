/*
 * Sample values for the landing page, each made once with @krypta/crypto
 * rather than typed, so what the page shows has the real shape of what the
 * product stores. None of them belongs to anyone.
 */

/**
 * A share link of the real shape (formShareLink in lib/form-link.ts): a v4
 * form id, then after the `#` a form data key and the fingerprint of a form
 * key. The part after `#` is never part of a request.
 */
export const SHARE_ORIGIN =
  "https://getkrypta.com/f/8957888f-e6d2-4c98-b3e9-c34464b02b25"
export const SHARE_FRAGMENT =
  "#key=Fd3BUPi5GzIoDmcBiPG-_BMTa2y6T8uhwPSaX3tzsA8&pk=2LboRHWG9jFBL6WiHw6R79hbnjyGub9-kcnSYXM5atE"

/** The request line a browser sends for that link: the path, never the fragment. */
export const SHARE_REQUEST = `GET ${new URL(SHARE_ORIGIN).pathname}`

/**
 * The first 320 characters of three stored values: a two-question schema
 * encrypted under a form data key, a file sealed to a form public key, and a
 * response sealed to the same key.
 */
export const SAMPLE_SCHEMA =
  "DWZjISh_tBBAuu8bxedR8nJZDuA-JqFD7N3cwhJOlQUzzqtQGKKmg0LRWGykZLXecrG-tI9gd7X-hsmf2yxrTSjbsdLL8Xihq9npQFQyd2ymAa8IhTaNhX1ZeJuXqHAB-917Cc94rvYPF1u8mP9t32xAPM_eyNtlqATjHxfdEAjfNgbldOJ9sMSnzwXkJ-cMAMIctUoNm5UzgExp8o4-8cFrlDdkoFoxu-e-WiMH1cITSkQZtebiVP4mE8s26RUnb5gSNHI9gBKEHkvQmA_wReDHXI66_GyklynIK6aXk-0DJlPpm3nck6Bbo9iVkzt9"
export const SAMPLE_ATTACHMENT =
  "SzJ2QM4th9q40R1WqrcHoxgMnNQLGz0VXGsB78RFrtmz4oVsI7jkE5HV3Rthq3oEemx2pxwiB-NqIUYhv_sxgblVcFbfLFCR4bTUIVLZxPnOa7-bVoME1HSY1p0vorstIU9AXEoHuHSmJww-2UGjd-6sW5P07K5t89MvZ8OEGSNRY9e7UzUM3hwWLB0XcYPkAjX0a8sZyKhV7W4Se562mWFjiWBEjDQe1bM7O4HJjAlxY_SFnp6dqan1OGbKjFQ9_p-FUCAXpHQ8O8T4bxJKyox837-aV3LIoeIJfs9kS0xKpPRBfp8FTZkcFFdSqB2v"
export const SAMPLE_RESPONSE =
  "SzJN33_mVMbP_DIlK5l_bio4BuBdfGdgO_fa6RUwAREfC09X3ejyJ5vjknGrwe35rNOL5xY3WliTbZDn3iwX22st7CS9UnxFKmmEf0KeIetajT67skI1fPWeBvezhgZgQmqD3I8-WWhO6z7fOs-DxqZtlJUeSRlRbPf_ZQ6Svj2hNgKKpJE8TI9kOsGAwMYqkbjaEUV8dFpkVGXo5nqY5lIvW1qyoAcmQG5JQoLXK6XsT99kQM4VYHR9nr0r6a_oZsXbTQw-47KglrVZR213JPl6UW5L-PHf-wCECf5RmPWw1SkfkPDQbuMMsHp3bT3c"
