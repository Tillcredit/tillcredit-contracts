# Guide for cooperative operators

You run the season: you choose dealers, set each farmer's credit, record harvest
deliveries, and write off lines that can't be repaid. Your wallet is the contracts'
**admin**. Keep its key safe.

Open [`/coop`](https://tillcredit.github.io/tillcredit-app/coop/) and connect the admin wallet.

## 1. Approve agro-dealers

Under **Agro-dealers**, paste the shop's Stellar address into **Dealer address** and press
**Approve**. Farmers can only spend credit at approved shops. Press **Revoke** to remove a
shop. If your pool has a guardian, the shop can be paid only after they confirm it.

## 2. Open a season credit line

Under **Season credit line**:

| Field | Example | Notes |
| --- | --- | --- |
| Farmer address | `G…` | the farmer's wallet |
| Limit (TUSDC) | 300 | the most they can spend this season |
| Fee % | 8 | flat fee added to each purchase, at most 50 |
| Days | 120 | purchases close after this |

Press **Open credit line**. A farmer who still owes from last season can't get a new line
until the old one is repaid or written off.

## 3. Open a harvest lot

Under **Harvest lots**, enter the **Buyer address**, the **Crop** (for example `maize`) and
**Price per kg (TUSDC)**, then press **Open lot**. The lot page opens.

## 4. Record deliveries

On the lot page, under **Record a delivery**, enter the **Farmer address** and **Kilograms**,
then press **Record delivery**. A second delivery by the same farmer adds to their total. A
lot holds up to 200 farmers.

Weights are your responsibility. The contract records them publicly but can't check the scale. Ask each
farmer to open the lot page and sign for their weight. If you typed a wrong weight, correct it before
the buyer pays: the old and new numbers both stay public.

## 5. After the buyer pays

Press **Pay next farmers** until the lot shows **Settled**. Each press pays 10 farmers. The
**Payouts** table shows the levy, the repayment and the amount paid to each farmer.

## 6. Write off a defaulted line

If a farmer can't repay after the season, find them under **Season credit line** and press
**Write off**. This works only after the due date, which is 90 days after purchases close. The loss
comes out of your reserve first, and funders share the rest. Use this only when the debt really can't be
recovered. After a bad season you can give a farmer more time instead.

If a buyer pulls out before paying, press **Cancel lot** on the lot page.

## 7. Give daily work to a field officer

As admin, enter their address under **Field operator** and press **Set for credit lines** and **Set
for lots**. From then on, that key opens lines and runs lots, and yours can't. Dealers, fees and
write-offs still need your key. To take the work back, enter your own address.

## 8. Show funders that you share the risk

Under **Safeguards**, as admin:

* **Add to reserve** puts the co-op's own money behind its lending. You can take it out only while
  nothing is lent.
* **Minimum reserve** stops new purchases when the reserve is smaller than this share of what is lent.
* **Caps** limit one farmer's line and what one dealer receives in 30 days.
* **Guardian** is someone your funders trust. They confirm new dealers and looser caps. Choose carefully:
  only they can hand the role to someone else.
