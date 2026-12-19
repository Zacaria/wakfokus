# Combat meter metrics

The meter counts combat damage, healing and effective armor for known players. Self-inflicted damage is excluded. Negative heals (`+-N PV`) are life lost and follow the same damage rules. Damage, healing and armor caused by a known summon are credited to its summoner. Regeneration-potion healing is excluded. Summon ownership is encounter-local; where the log does not identify an owner, the meter cannot safely attribute the action.
