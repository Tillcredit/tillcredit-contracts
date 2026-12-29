# Guide for funders

You put money into the pool. It is lent to farmers as seed and fertilizer. When they sell
their harvest, you get it back plus the fees they paid.

## Before you start

1. Install the [Freighter](https://www.freighter.app/) wallet and switch it to **Testnet**.
2. Get free test XLM and a TUSDC balance. The [`/demo`](https://tillcredit.github.io/tillcredit-app/demo/)
   page does both.
3. Your wallet needs a TUSDC trustline. The app shows a button to add it if it's missing.

## Deposit

1. Open [`/pool`](https://tillcredit.github.io/tillcredit-app/pool/) and connect Freighter.
2. Type an amount under **Deposit** and press **Deposit**.
3. Approve the transaction in Freighter.

You receive pool shares. **Your shares** and **Your position is worth** update after the
transaction confirms.

## Check the safeguards first

The Fund page shows who the guardian is, how much of its own money the co-op has at risk, and the lending
caps. If they are missing, you are trusting the co-op admin alone. See
[Trust assumptions](../protocol/trust-and-limits.md#limits-on-the-co-op-admin).

## How your money grows or shrinks

* Each fee a farmer repays raises the value of every share.
* If the co-op writes off a farmer who can't repay, the co-op's reserve pays first. Only the rest lowers
  the value of every share.
* The [economic model](../protocol/economic-model.md) shows the numbers. At an 8% fee, the
  pool breaks even if 7.4% of borrowers repay nothing.

## Withdraw

Type an amount under **Withdraw** and press **Withdraw**. **Free in pool now** shows how much can
leave right away. During the growing season, much of the pool may be with farmers until harvest.

### Waiting in line

If you ask for more than is free, the button changes to **Wait in line**:

1. Your shares are locked and you get a place in the queue, shown under **Waiting to withdraw**.
2. As farmers repay, press **Pay waiting funders**. Anyone can press it, and the oldest request is
   paid first. You may be paid in parts.
3. Press **Cancel** to leave the line and get the unpaid shares back.

You are paid the share price of the day the money leaves, so you still earn fees and still share
losses while you wait. Money owed to people in line is not lent out again.
