import generated.colour;
import shared.viewed;
import shared.wanting;
import shared.world;

#include "coded/answers.slang"

bool isItsTurnToTell()
{
    uint among = frame.tellsOneIn;

    if (among == 0)
    {
        return false;
    }

    uint now = frame.index % (among * among);

    return all(DispatchRaysIndex().xy % among == uint2(now % among, now / among));
}

void hears(uint texture, Reach reach)
{
    if (!isItsTurnToTell())
    {
        return;
    }

    uint slot = texture & BITS_OF_THE_SLOT;
    uint told;
    uint stride;
    float2 size;

    wanted.GetDimensions(told, stride);
    textures[NonUniformResourceIndex(slot)].GetDimensions(size.x, size.y);

    if ((slot + 1) * WORDS_OF_A_SLOT > told)
    {
        return;
    }

    float texels = max(texelsBetweenReads(size, reach), 1e-6);

    asks(texture, toldOf(sqrt(size.x * size.y) / texels), reach.level < 0.0 ? BY_PIXELS : BY_RAYS);
}

#include "coded/hollow.slang"

[shader("callable")]
void computeMain(inout Coded coded)
{
    coded = workedOutBy(0, coded);
    coded.metres = letsThroughByCode;
    coded.thing = sheenOfTheCode(coded.finish.z);
    coded.rows.xy = seepingOfTheCode();
    coded.rows.zw = polishOfTheCode(coded);
}

[shader("callable")]
void holedMain(inout Holed holed)
{
    Instance instance = instances[holed.slot];

    workedOutBy(0, codedWhereMet(instance, materials[instance.material], holed.triangle, holed.between));
    holed.alpha = isThereByCode;
}
