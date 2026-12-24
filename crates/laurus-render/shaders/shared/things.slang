module things;

import shared.laidover;
import shared.world;

public bool isOfOneThing(uint instance, uint other)
{
    uint thing = instances[instance].thing;

    return other == instance || (thing != NO_THING && instances[other].thing == thing);
}
