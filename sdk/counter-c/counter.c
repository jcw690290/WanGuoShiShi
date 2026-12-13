#include "wgss.h"

static void handle(Json r) {
  Json op = FIELD(r, "op"), msg = FIELD(r, "message"),
       payload = FIELD(msg, "payload");
  uint32_t value, amount;
  if (IS(op, "init")) {
    PUT("{\"status\":\"applied\",\"next_state\":{\"value\":0},\"result\":null,"
        "\"events\":[],\"notes\":[]}");
    return;
  }
  if (IS(op, "validate_event")) {
    if (unsigned_field(payload, "\"value\"", &value))
      read_null();
    else
      fault();
    return;
  }
  if (!unsigned_field(FIELD(r, "state"), "\"value\"", &value)) {
    fault();
    return;
  }
  if (IS(op, "validate_state")) {
    read_null();
    return;
  }
  if (IS(op, "query")) {
    if (!equal(payload, "{}")) {
      REJECT("expected {}");
      return;
    }
    PUT("{\"status\":\"applied\",\"result\":{\"value\":");
    number(value);
    PUT("}}");
    return;
  }
  if (!IS(op, "command")) {
    fault();
    return;
  }
  uint64_t sample = wgss_random();
  if (!unsigned_field(payload, "\"amount\"", &amount) || !amount ||
      amount > UINT32_MAX - value) {
    REJECT("invalid amount");
    return;
  }
  value += amount;
  PUT("{\"status\":\"applied\",\"next_state\":{\"value\":");
  number(value);
  PUT("},\"result\":{\"value\":");
  number(value);
  PUT(",\"sample\":\"");
  number(sample);
  PUT("\"},\"events\":[{\"name\":\"changed\",\"schema\":1,\"payload\":{"
      "\"value\":");
  number(value);
  PUT("}}],\"notes\":[]}");
}
WGSS_PLUGIN(handle)
