module layered;

import shared.chance;
import shared.lighting;
import shared.resolving;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.wanting;
import shared.world;

static const uint MOST_LAYERS = 8;
static const float METRES_FROM_A_PANE = 0.05;
static const float SHARE_BEFORE_WHAT_IS_SEEN = 0.01;
static const float METRES_BEFORE_WHAT_IS_SEEN = 0.05;
static const float PAST_A_LAYER = 2e-5;
static const float CLEAR = 0.05;
public static const uint SCATTERS = 0;
public static const uint MIRRORS = 1;
static const uint WAYS_A_PANE_IS_LIT = 2;

public struct Layers
{
    public uint2 behind;
    public float3 passed;
    public float3 scatters;
    public float mirrors;
    public uint2 front;
    public uint2 chosen[WAYS_A_PANE_IS_LIT];
    float together[WAYS_A_PANE_IS_LIT];
    public bool isGlazed;

    public static Layers noneBefore(uint2 found)
    {
        Layers layers;

        layers.behind = found;
        layers.passed = 1.0;
        layers.scatters = 0.0;
        layers.mirrors = 0.0;
        layers.front = found;
        layers.isGlazed = false;

        for (uint way = 0; way < WAYS_A_PANE_IS_LIT; way++)
        {
            layers.chosen[way] = found;
            layers.together[way] = 0.0;
        }

        return layers;
    }

    [mutating]
    void weighs(uint way, uint2 found, float weight, float chance)
    {
        together[way] += weight;

        if (weight > 0.0 && chance * together[way] < weight)
        {
            chosen[way] = found;
        }
    }
};

bool isBlended(Material material)
{
    return (material.flags & (CUT_BY_CHANCE | CUT_BY_CODE)) == CUT_BY_CHANCE && material.transmission <= 0.0 && all(material.glow <= 0.0);
}

bool isAPane(Material material)
{
    return material.transmission > 0.0 && (material.flags & SOLID) == 0;
}

public bool mayBeGlazed(uint2 found)
{
    if (found.x == 0)
    {
        return false;
    }

    Material material = materials[instances[found.x - 1].material];

    return isAPane(material) || isBlended(material);
}

public Layers layersBefore(uint2 pixel, uint2 found, float2 at, float3 along)
{
    Chance chance = Chance.of(pixel, frame.index, 5);
    float length = length(along);
    float3 toward = along / length;
    float nearest = max(
        farAlong(found, along) * length * (1.0 - SHARE_BEFORE_WHAT_IS_SEEN) - METRES_BEFORE_WHAT_IS_SEEN,
        0.0);
    float farthestLayer = 0.0;
    uint layersMet = 0;
    Layers layers = Layers.noneBefore(found);

    for (uint turn = 0; turn < MOST_LAYERS; turn++)
    {
        Struck hit = struckByWhatIsThereAtAll(0.0, toward, nearest, chance);

        if (!hit.anything)
        {
            layers.behind = 0;

            break;
        }

        uint2 one = uint2(hit.instance + 1, hit.triangle);

        layers.behind = one;

        Material material = materials[instances[hit.instance].material];
        bool isPane = isAPane(material);
        bool isBeside = !layers.isGlazed || hit.far - farthestLayer < METRES_FROM_A_PANE;

        if (!(isPane && isBeside) && !isBlended(material))
        {
            break;
        }

        Covered covered = coveredBy<true, true>(one, at, along);
        float alpha = isPane
            ? 1.0
            : saturate(colourOf(covered.material, covered.laying.at, covered.laying.reach).a);

        tellsWhatAPixelWants(covered.material, covered.laying);
        nearest = hit.far * (1.0 + PAST_A_LAYER);

        if (!isBeside)
        {
            if (chance.one() < alpha)
            {
                break;
            }

            continue;
        }

        if (isPane && (covered.surface.roughness > CLEAR || covered.surface.transmission <= 0.0))
        {
            break;
        }

        covered.surface.polish = 0;

        Lobes lobes = lobesOf(covered.surface, -toward);
        float3 scatters = layers.passed * (lobes.diffuse + lobes.sheen) * alpha;
        float mirrors = luminance(layers.passed) * lobes.reflected * alpha;

        layers.scatters += scatters;
        layers.mirrors += mirrors;
        layers.weighs(SCATTERS, one, luminance(scatters), chance.one());
        layers.weighs(MIRRORS, one, mirrors, chance.one());
        layers.passed *= isPane
            ? covered.surface.tintsWhatPasses() * lobes.through
            : float3(1.0 - alpha);
        layers.isGlazed = layers.isGlazed || isPane;
        farthestLayer = isPane ? hit.far : farthestLayer;
        layers.front = layersMet == 0 ? one : layers.front;
        layersMet++;
    }

    return layers;
}
