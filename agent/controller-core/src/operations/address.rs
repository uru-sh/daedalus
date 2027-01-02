use super::{asks, read, write, Access::Owner, Action};

// The addresses that apps have on the internet (card 10.8). Opening one and making a new key
// ask for a passkey again, so they are with the sign-in (`/access/api/address/…`). An
// assistant is offered none of this, for good.
pub(super) const ACTIONS: &[Action] = &[
    read("address.page", Owner)
        .answers("AddressPage")
        .browser("address", "fetchAddressesFn"),
    // Begins a sign-in with Cloudflare. Its page is in `address.page`.
    asks("address.sign_in", Owner)
        .answers("AddressDid")
        .browser("address", "signInFn"),
    // The address of the page that did not open, where the browser is on another computer.
    asks("address.paste", Owner)
        .takes("{ address: string }")
        .answers("AddressDid")
        .browser("address", "pasteFn"),
    write("address.sign_out", Owner)
        .answers("AddressDid")
        .browser("address", "signOutFn"),
    // How the last change ended was read.
    write("address.read", Owner)
        .answers("AddressDid")
        .browser("address", "readFn"),
    // This home is a copy: whether its first one still lives.
    asks("address.copy", Owner)
        .takes("{ lives: boolean }")
        .answers("AddressDid")
        .browser("address", "copyFn"),
    // At once, and without the internet.
    write("address.close", Owner)
        .takes("{ app: string }")
        .answers("AddressDid")
        .browser("address", "closeFn"),
    // Takes the closed names of one computer away at Cloudflare.
    asks("address.remove", Owner)
        .takes("{ computer: string }")
        .answers("AddressDid")
        .browser("address", "removeFn"),
    // For the next phone. It changes nothing; no reader and no device that only looks has it.
    read("address.key", Owner)
        .secret()
        .takes("{ app: string }")
        .answers("AddressKey")
        .browser("address", "keyFn"),
];
