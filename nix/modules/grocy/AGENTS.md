# Grocy

## Traps

- PHP refuses to run as root, so `PUID` stays unset: the image's own user, 911, owns the data.
- Before an update, look for the class of `auth-class` in the new image. It moved in v4.7.1
  (`Middleware\*` to `Middleware\Auth\*`), and when it is wrong Grocy answers 500 to every request
  and writes nothing. `podman exec grocy find /app/www -ipath '*iddleware/Auth*'` finds it.
- Its API without a key answers 500 with a stack trace. So the door is open for the header of the
  key, never for `/api`.

## Decided

- Everyone who passes the sign-in is Grocy's `admin`: its data is shared.
- An assistant gets a few of the tools (`files/tools.yaml`): with all 55 it chooses badly.
- `SERIALIZE_STRUCTURED_TO_CONTENT`: Open WebUI reads only the text of an answer.
