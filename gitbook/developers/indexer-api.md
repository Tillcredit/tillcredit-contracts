# Indexer API

The indexer follows the three contracts through Soroban RPC `getEvents`, stores every event
in Postgres, and serves read-only JSON. The contracts remain the source of truth. The
indexer adds history and totals that the contracts don't store.

The testnet instance runs at `https://tillcredit-indexer.onrender.com`. It is on Render's free plan, so after 15 idle minutes
it sleeps and the first request can take about a minute.

Amounts are decimal strings in base units (7 decimals): `"2000000000"` is 200 TUSDC.
Errors use one shape:

```json
{ "error": { "code": "bad_address", "message": "address must be a G… account or C… contract id" } }
```

## GET /v1/health

```json
{ "ok": true, "last_ledger": 6129486, "lag_seconds": 3, "skipped_ledgers": 0,
  "reconciliation": { "checked_at": "2026-12-26T09:25:42Z", "checks": 4, "mismatches": 0 } }
```

`ok` is false if the indexer hasn't completed a poll in the last 5 minutes. `reconciliation` is the
last comparison of the index with the contracts: total shares, lent principal and farmers' debts.

The full machine-readable description is at `/v1/openapi.json` (OpenAPI 3.1).

## GET /v1/withdrawals?funder=&status=

The pool's withdrawal queue, waiting entries first. `status` is `waiting`, `paid` or `returned`.

## GET /v2/activity and /v2/lots

The whole history in pages, newest first: `{"items": [...], "next_cursor": "..."}`. Send
`next_cursor` back as `?cursor=` until it is `null`. `limit` is 1 to 200, 20 by default. Lots also
take `buyer` and `status`.

## GET /metrics

Prometheus metrics: ingest lag, events by name, RPC errors, latency and mismatches.

## GET /v1/export

Every event as JSON Lines. An empty indexer database restores itself from a daily copy of this.

## GET /v1/stats

The response below was captured from the testnet deployment on 7 Dec 2026:

```json
{
  "farmers": 4, "dealers": 1, "funders": 2,
  "redeemed_total": "2000000000", "repaid_total": "0",
  "lots_settled": 0, "paid_to_farmers": "0", "levy_total": "0"
}
```

## GET /v1/stats/daily

Money moved per UTC day, oldest first. Quiet days are included as zeros, and the days add up to the
totals in `/v1/stats`. `?from=` and `?to=` are dates, both included. The default is the last 30 days,
and one request covers at most 366.

```json
[
  {
    "day": "2026-12-24",
    "redeemed": "5000000000",
    "repaid": "5400000000",
    "paid_to_farmers": "4820000000",
    "levy": "180000000"
  }
]
```

## GET /v1/activity?limit=20

Returns the latest decoded events (`limit` from 1 to 200):

```json
[{
  "id": "0026322737865744384-0000000002", "name": "redeemed",
  "contract_id": "CDBV2FAZEBXJ3OCKW2VAO42NP3CBTYWIUI4P4OIHE2VUJCCX63IDCBCX",
  "ledger": 6128740, "closed_at": "2026-12-07T18:15:49Z",
  "tx_hash": "c239edf2d447783a368e684afbdc7f10966a864fb8c18f8d9f32c9cea81cbba9",
  "topics": ["redeemed", "GDFD325J2XTCRPECCDRACOET5GUYMVNMYNT3UUUOHDXUNBRRIUN5E7EY",
             "GANPQ7OQI7GSE7R4BVXZU5O76ZBHMRKWXHKYCTP26ITTI75ABSRJVHUI"],
  "data": { "amount": "500000000", "fee": "40000000",
            "invoice": "1c765d25767982d45f8d1183897caf949ec423651f86c91363aca64cb70a38c7" }
}]
```

This is a real event: a farmer spent 50 TUSDC at the demo dealer and paid a 4 TUSDC fee (8%).

## GET /v1/farmers/{address}

```json
{
  "credit_line": {
    "farmer": "GBPGLVEK6WUFBZ2QM56BP7NKBQ2BLVUHIIFVOPQDPLJOYSXQEBABBXKO",
    "credit_limit": "3000000000", "interest_bps": 800,
    "expires_at": "2027-04-06T19:19:06Z", "opened_at": "2026-12-07T19:19:09Z",
    "drawn": "0", "principal_repaid": "0", "interest_repaid": "0", "fees": "0", "written_off": "0"
  },
  "redemptions": [],
  "payouts": [],
  "repayments": [],
  "held": "0"
}
```

`repayments` lists direct repayments from a wallet. `held` is money waiting in the settlement
contract for this farmer to claim.

`redemptions[]` items have the shape
`{event_id, farmer, dealer, amount, fee, invoice, tx_hash, at}`. `payouts[]` items have the shape
`{event_id, lot_id, farmer, gross, levy, repaid, paid, tx_hash, at}`.

## GET /v1/dealers · GET /v1/dealers/{address}/redemptions

```json
[{ "address": "GANPQ7OQI7GSE7R4BVXZU5O76ZBHMRKWXHKYCTP26ITTI75ABSRJVHUI",
   "approved": true, "redeemed_total": "2000000000", "redemptions": 4 }]
```

## GET /v1/funders/{address}

```json
{ "address": "G…", "shares": "100000000000", "deposited": "100000000000", "withdrawn": "0" }
```

## GET /v1/lots?buyer=&status=

`status` is one of `open`, `paid`, `settled` or `cancelled`.

```json
[{
  "id": 1, "buyer": "GDJLJDIZTDCOVCQCYEN2SRGJQJDAEZYOCDRF4Q6IKQ7EPDICNVHGLGDF",
  "crop": "maize", "price_per_kg": "4500000", "total_kg": "2000", "status": "open",
  "paid_total": "0", "levy_total": "0",
  "created_at": "2026-12-07T18:13:09Z", "updated_at": "2026-12-07T18:15:59Z"
}]
```

## GET /v1/lots/{id}

```json
{ "lot": { "id": 1, "…": "…" },
  "deliveries": [{ "farmer": "G…", "kg": "500" }],
  "payouts": [] }
```

## POST /v1/demo/onboard (testnet only)

Request body:

```json
{ "address": "GBPGLVEK6WUFBZ2QM56BP7NKBQ2BLVUHIIFVOPQDPLJOYSXQEBABBXKO" }
```

Response:

```json
{
  "address": "GBPGLVEK6WUFBZ2QM56BP7NKBQ2BLVUHIIFVOPQDPLJOYSXQEBABBXKO",
  "minted": "5000000000", "credit_limit": "3000000000",
  "payment_tx": "5d5b55b1d5a18a2038cd340989f26f042af336185357ae8abf338a06f01558fb",
  "credit_tx": "65a4743c7c9bc88cc4399df51dcdd661362e964fb8ef1c720a12dc76f42b45a3"
}
```

The endpoint sends 500 TUSDC and opens a 300 TUSDC line at 8% for 120 days, once per
address. It can fail with:

* `409 already_onboarded`: this address was already onboarded.
* `400 no_trustline`: fund the account and add the TUSDC trustline first.
* `409 outstanding_debt`: the address still owes on its current line.
