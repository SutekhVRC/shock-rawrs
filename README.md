# shock-rawrs

Shocker hubs over USB serial, locally (no account, nothing through a cloud):

- `shock_rawrs::pishock`: hubs running PiShock's firmware.
- `shock_rawrs::openshock`: hubs running OpenShock's firmware. Shockers are
  addressed by model and RF id. Not yet tried on a hub.
- `shock_rawrs::detect::detect(port)`: which of the two a port has, found by
  asking (OpenShock also runs on PiShock's boards, so a USB id can't tell).
- `shock_rawrs::hub::Hub`: beep, vibrate, shock and stop on either.

Formerly `pishock-rawrs`.

## Examples

```sh
cargo run --example detect -- /dev/ttyUSB0
cargo run --example openshock -- /dev/ttyUSB0 info
cargo run --example openshock -- /dev/ttyUSB0 sound caixianlin 12345 0 500
cargo run --example pishock_get_info
```
