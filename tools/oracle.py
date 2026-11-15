"""Independent state model used only to validate saved action transcripts."""

from copy import deepcopy

MODES = {"freight": (6, 12, 15), "soundings": (3, 12, 15),
         "lanterns": (2, 12, 18), "regatta": (4, 12, 15)}
DOCKS = [(0, -3), (3, -3), (3, 0), (0, 3), (-3, 3), (-3, 0)]
ISLANDS = {(0, 0), (1, 0), (-1, 1), (0, -1)}
FOG = {(1, -2), (2, -2), (-1, 2), (-2, 2), (2, 0), (-2, 0), (0, 2), (0, -2), (2, -3), (-2, 3)}
BEACONS = [(1, -3), (3, -1), (0, 2), (-2, 2), (-2, -1)]
BUOYS = [(1, -2), (2, 0), (-1, 2), (-2, 0)]
REEFS = {
    "freight": {(1, -1), (-1, 2), (2, 0), (-2, 1)},
    "soundings": {(2, -1), (-2, 1)},
    "lanterns": {(0, 1), (1, -2), (2, 0), (-2, 0)},
    "regatta": {(2, -2), (-2, 0), (0, 2), (-1, -1)},
}
MOVES = {
    "sail": ("to",), "survey": ("tile",), "load": (), "deliver": (), "light": (), "check_in": (),
    "anchor": (), "offer": ("to", "give", "take"), "counter": ("id", "give", "take"),
    "accept": ("id",), "decline": ("id",), "cancel": ("id",),
}


class SemanticError(Exception):
    pass


def require(condition, message):
    if not condition:
        raise SemanticError(message)


def terrain_draws(seed, fog_key):
    mask32 = (1 << 32) - 1
    mask64 = (1 << 64) - 1
    secret = (fog_key[0] << 32) + fog_key[1]
    for position in range(1, 38):
        x = (seed + position * 0x9E3779B9) & mask32
        x = ((x ^ (x >> 16)) * 0x21F0AAAD) & mask32
        x = ((x ^ (x >> 15)) * 0x735A2D97) & mask32
        y = (secret + position * 0x9E3779B97F4A7C15) & mask64
        y = ((y ^ (y >> 30)) * 0xBF58476D1CE4E5B9) & mask64
        y = ((y ^ (y >> 27)) * 0x94D049BB133111EB) & mask64
        yield (x ^ (x >> 15)) % 6, (y ^ (y >> 31)) % 6


def initial(record):
    mode, seed, secret = record["mode"], record["seed"], record["fog_key"]
    require(mode in MODES, "unsupported scenario or illegal scenario combination")
    require(type(seed) is int and 0 <= seed < 2**32 and len(secret) == 2
            and all(type(key) is int and 0 <= key < 2**32 for key in secret), "invalid initial randomness")
    coordinates = [(q, r) for r in range(-3, 4) for q in range(-3, 4) if abs(q + r) <= 3]
    markers = BEACONS if mode == "lanterns" else BUOYS if mode == "regatta" else []
    marks = {cell: number for number, cell in enumerate(markers)}
    tiles = []
    for id, ((q, r), (visible_draw, hidden_draw)) in enumerate(zip(coordinates, terrain_draws(seed, secret))):
        cell = (q, r)
        dock = DOCKS.index(cell) if cell in DOCKS else None
        fog = mode == "soundings" and cell in FOG
        draw = hidden_draw if fog else visible_draw
        if dock is not None:
            ground = "dock"
        elif cell in marks:
            ground = "beacon" if mode == "lanterns" else "buoy"
        elif cell in ISLANDS:
            ground = "island"
        elif cell in REEFS[mode] or (fog and draw < 2):
            ground = "reef"
        else:
            ground = "current" if draw < 4 else "sea"
        tiles.append(dict(id=id, q=q, r=r, terrain=ground, dock=dock, marker=marks.get(cell),
                          fog=fog, surveyed_by=None, lit_by=None))
    names = [player["name"] for player in record["players"]]
    require(2 <= len(names) <= 6 and all(0 < len(name.strip()) <= 24 for name in names), "invalid initial captains")
    players = [dict(name=name, tile=coordinates.index(DOCKS[(seed + seat) % 6]),
                    cargo=[0, 0, 0], score=0, deliveries=0, progress=0) for seat, name in enumerate(names)]
    markets = [dict(supply_good=slot % 3, demand_good=(slot + 1 + seed % 2) % 3, stock=3) for slot in range(6)]
    expected = dict(rules=1, mode=mode, seed=seed, fog_key=secret, tiles=tiles, players=players, markets=markets,
                    reserve=[12, 12, 12], turn=1, round=1, active=0, points=4, revision=0,
                    next_offer=1, offers=[], trade_history=[], winners=None)
    require(expected == without_events(record), "genesis does not match independent map and supply construction")
    return deepcopy(expected)


def without_events(record):
    return {key: value for key, value in record.items() if key != "events"}


def adjacent(a, b):
    q, r = a["q"] - b["q"], a["r"] - b["r"]
    return (abs(q) + abs(r) + abs(q + r)) == 2


def swap(hold, give, take):
    require(all(a >= b for a, b in zip(hold, give)), "trade attempts to spend cargo already used or absent")
    result = [a - b + c for a, b, c in zip(hold, give, take)]
    require(sum(result) <= 5, "trade exceeds a hold's capacity")
    return result


def close(state, quote, disposition):
    state["offers"].remove(quote)
    state["trade_history"].append({"offer": quote, "disposition": disposition})


def expire(state):
    for quote in state["offers"][:]:
        close(state, quote, "expired")


def radio(state, seat, move, kind):
    offers, players = state["offers"], state["players"]
    quote = None
    if "id" in move:
        quote = next((offer for offer in offers if offer["id"] == move["id"]), None)
        require(quote is not None, "trade retries an already closed offer or references a nonexistent one")
    if kind in {"offer", "counter"}:
        if quote:
            require(quote["to"] == seat, "counter lacks recipient authority")
        target = quote["from"] if quote else move["to"]
        require(type(target) is int and 0 <= target < len(players) and seat != target
                and state["active"] in {target, seat}, "trade lacks the active captain")
        give, take = move["give"], move["take"]
        for units in [give, take]:
            require(isinstance(units, list) and len(units) == 3 and all(type(n) is int and n >= 0 for n in units)
                    and 1 <= sum(units) <= 3, "trade contains invalid quantities")
        require(all(min(out, incoming) == 0 for out, incoming in zip(give, take)), "trade swaps an identical good")
        swap(players[seat]["cargo"], give, take)
        issued = sum(entry["offer"]["turn"] == state["turn"] for entry in state["trade_history"]) + len(offers)
        require(issued < 16 and (quote or len(offers) < 8), "trade exceeds radio budget")
        if quote:
            close(state, quote, "countered")
        offers.append(dict(id=state["next_offer"], **{"from": seat}, to=target, give=give, take=take,
                           previous=quote["id"] if quote else None, turn=state["turn"]))
        state["next_offer"] += 1
    elif kind == "accept":
        require(quote["to"] == seat and quote["turn"] == state["turn"], "trade lacks current recipient consent")
        sender = players[quote["from"]]
        receiver = players[seat]
        sender["cargo"] = swap(sender["cargo"], quote["give"], quote["take"])
        receiver["cargo"] = swap(receiver["cargo"], quote["take"], quote["give"])
        close(state, quote, "accepted")
    else:
        require(quote["from" if kind == "cancel" else "to"] == seat, "trade closure lacks authority")
        close(state, quote, "cancelled" if kind == "cancel" else "declined")


def order(state, seat, move, kind):
    require(seat == state["active"], "ship order from a captain without the helm")
    mode, players, tiles, markets = (state["mode"], state["players"], state["tiles"], state["markets"])
    player = players[seat]
    hold, current = player["cargo"], tiles[player["tile"]]
    cost = 1
    if kind == "anchor":
        expire(state)
        state["turn"] += 1
        state["active"] = state["active"] + 1 if state["active"] + 1 < len(players) else 0
        state["points"] = 4
        if state["active"] == 0:
            if state["round"] == MODES[mode][2]:
                ranks = [(person["progress"], person["score"]) for person in players]
                state["winners"] = [index for index, rank in enumerate(ranks) if rank == max(ranks)]
            else:
                state["round"] += 1
                for market in markets:
                    good = market["supply_good"]
                    if market["stock"] < 3 and state["reserve"][good] > 0:
                        market["stock"] += 1
                        state["reserve"][good] -= 1
        return
    if kind in {"sail", "survey"}:
        target_id = move["to" if kind == "sail" else "tile"]
        require(type(target_id) is int and 0 <= target_id < len(tiles), "ship order targets an invalid tile")
        target = tiles[target_id]
        require(adjacent(current, target), "ship order targets a nonadjacent tile")
        if kind == "sail":
            require(target["terrain"] != "island" and not target["fog"], "sailing bypasses an obstacle")
            player["tile"] = target_id
            if target["terrain"] == "reef":
                cost = 2 if state["round"] % 2 else 3
        else:
            require(mode == "soundings" and target["fog"], "illegal or repeated survey")
            target["fog"] = False
            target["surveyed_by"] = seat
            player["score"] += 3
            player["progress"] += 1
            cost = 2
    if kind in {"load", "deliver"}:
        require(current["dock"] is not None, "market operation outside dock")
        market = markets[current["dock"]]
        if kind == "load":
            require(market["stock"] > 0 and sum(hold) < 5, "load violates stock or cargo capacity")
            market["stock"] -= 1
            hold[market["supply_good"]] += 1
        else:
            good = market["demand_good"]
            require(hold[good] > 0, "delivery fabricates demanded cargo")
            hold[good] -= 1
            state["reserve"][good] += 1
            player["deliveries"] += 1
            player["score"] += 2 if mode == "freight" else 1
            player["progress"] += int(mode == "freight")
    if kind == "light":
        require(mode == "lanterns" and current["terrain"] == "beacon" and current["lit_by"] is None,
                "illegal or repeated beacon")
        player["cargo"] = swap(hold, [0, 1, 1], [0, 0, 0])
        state["reserve"][1] += 1
        state["reserve"][2] += 1
        current["lit_by"] = seat
        player["score"] += 4
        player["progress"] += 1
        cost = 2
    if kind == "check_in":
        require(mode == "regatta" and current["terrain"] == "buoy"
                and current["marker"] == player["progress"], "buoy visited out of order")
        player["score"] += 3
        player["progress"] += 1
    require(state["points"] >= cost, "ship order exceeds remaining action points")
    state["points"] -= cost
    progress, score, _ = MODES[mode]
    if player["progress"] >= progress and player["score"] >= score:
        expire(state)
        state["winners"] = [seat]


def public_check(view, state):
    require(set(view) == {"rules", "mode", "tiles", "players", "markets", "turn", "round", "active",
                         "points", "revision", "seat", "cargo", "offers", "trade_history", "legal", "events",
                         "winners"}, "public view adds fields outside its allowed projection")
    require(view["seat"] is None and view["cargo"] is None and not view["offers"] and not view["trade_history"]
            and not view["legal"], "public view leaks a private hand, quote or legal-order mask")
    public_tiles = [{**{key: value for key, value in tile.items() if key != "fog"},
                     "terrain": None if tile["fog"] else tile["terrain"]} for tile in state["tiles"]]
    require(view["tiles"] == public_tiles, "public view reveals a hidden tile or changes the board")
    public_players = [{**{key: value for key, value in player.items() if key != "cargo"},
                       "cargo_count": sum(player["cargo"])} for player in state["players"]]
    require(view["players"] == public_players, "public player projection contains a forged score or hidden hand")
    for key in ["rules", "mode", "markets", "turn", "round", "active", "points", "revision", "winners"]:
        require(view[key] == state[key], "public view is inconsistent with replay at " + key)


def check_trace(trace):
    state = initial(trace["genesis"])
    journal = trace["journal"]
    require(0 < len(journal) <= 4096, "missing or oversized journal")
    for entry in journal:
        seat, move = entry["seat"], entry["action"]
        require(type(seat) is int and 0 <= seat < len(state["players"]) and state["winners"] is None,
                "invalid actor or order after game end")
        kind = move.get("type")
        require(kind in MOVES and set(move) == {"type", *MOVES[kind]}, "invalid action form")
        if kind in {"offer", "counter", "accept", "decline", "cancel"}:
            radio(state, seat, move, kind)
        else:
            order(state, seat, move, kind)
        for good, reserve in enumerate(state["reserve"]):
            total = sum(player["cargo"][good] for player in state["players"])
            total += sum(market["stock"] for market in state["markets"] if market["supply_good"] == good)
            require(reserve >= 0 and reserve + total == 18, "cargo conservation failed")
        state["revision"] += 1
    require(state["winners"], "forged completion: saved orders do not finish the voyage")
    require(state == without_events(trace["final_state"]), "saved final state or score differs from independent replay")
    public_check(trace["public"], state)
    require(trace["public"]["events"] == trace["final_state"]["events"], "public event log differs from saved final log")
    return state
