# Warframe Market Helper
![Image](assets/preview.png)

This program breaks down the Warframe Market into categories. I wanted to be able to use my syndicate standing to sell syndicate mods to those on [Warframe Market](http://warframe.market) looking to buy specific syndicate mods. So I made this program to categorically search for orders from the market.

Currently the program searches for all items of a given category and then refreshes the orders after 20 seconds if "Auto Refresh" is checked.

Performance is bottlenecked by the [Warframe Market API's](https://42bytes.notion.site/WFM-Api-v2-Documentation-5d987e4aa2f74b55a80db1a09932459d) rate limit of 3/sec.