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

## How your money grows or shrinks

* Each fee a farmer repays raises the value of every share.
* If the co-op writes off a farmer who can't repay, the lost principal lowers the value of
  every share.
* The [economic model](../protocol/economic-model.md) shows the numbers. At an 8% fee, the
  pool breaks even if 7.4% of borrowers repay nothing.

## Withdraw

Type a number of shares under **Withdraw** and press **Withdraw**. You can only take out
money that isn't lent out right now. During the growing season, much of the pool may be
with farmers until harvest. If so, the app shows the message "The pool does not have enough
free funds right now."
