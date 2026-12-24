module scattering;

import generated.colour;
import generated.brushed;
import generated.sheen;
import shared.chance;
import shared.shape;
import shared.viewed;
import shared.world;

static const float SMOOTHEST = 0.002;
static const float LEAST_SHARE_OF_A_LOBE = 0.1;
static const float MOST_REFLECTED_BY_A_SOLID = 0.9;
public static const float SMOOTH_AS_A_MIRROR = 0.4;
public static const float NOT_TRACED = -1.0;
static const float WENT_THROUGH = -2.0;
static const float LEAST_OFTEN_EITHER_WAY = 0.25;
static const float SHARE_A_LEAF_SENDS_EVENLY = 0.25;
static const float MEAN_SHARE_OF_AN_EDGE = 1.0 / 21.0;
public static const float REFLECTED_BY_A_COAT = 0.04;

public struct Scattered
{
    public float3 toward;
    public float3 weight;
    public float density;
    public float spread;
    public bool passesThrough;
};

public struct Lobes
{
    public float3 from;
    public float3 normal;
    public float3 diffuse;
    public float3 specular;
    public float3 brightened;
    public float alpha;
    public float shareOfSpecular;
    public float reflected;
    public float through;
    public float oftenThrough;
    public float letsThrough;
    public float3 sheen;
    public float shareOfSheen;
    public float sheenNarrowed;
    public float sheenLeant;
    public float3 whole;
    public float3 along;
    public float alphaAlong;
    public float coat;
    public float coatWhole;
    public float coatBrightened;
    public float coatAlpha;
    public float3 coatNormal;
    public float shareOfTheCoat;
    public bool mirrorsBeneath;
    public bool mirrorsByItsCoat;

    public bool hasAGrain()
    {
        return anyIsPolished() && alphaAlong > alpha;
    }

    public bool isCoated()
    {
        return anyIsPolished() && coat > 0.0;
    }

    float3 drawnOut(float3 way)
    {
        return float3(
            dot(way, along) * alphaAlong,
            dot(way, cross(normal, along)) * alpha,
            dot(way, normal));
    }

    [mutating]
    public void hasNoPolish()
    {
        along = 0.0;
        alphaAlong = alpha;
        coat = 0.0;
        coatWhole = 0.0;
        coatBrightened = 1.0;
        coatAlpha = SMOOTHEST;
        coatNormal = normal;
        shareOfTheCoat = 0.0;
        mirrorsBeneath = true;
        mirrorsByItsCoat = false;
    }

    public Lobes asItsCoat()
    {
        Lobes lobes = this;

        lobes.normal = coatNormal;
        lobes.specular = REFLECTED_BY_A_COAT;
        lobes.brightened = coatBrightened;
        lobes.alpha = coatAlpha;
        lobes.hasNoPolish();

        return lobes;
    }
};

struct Sheened
{
    float3 gives;
    float leaves;
    float narrowed;
    float leant;
};

public float luminance(float3 working)
{
    return dot(working, WORKING_LUMINANCE);
}

public float3 reflectedHead(float3 specular, float cosine)
{
    float away = saturate(1.0 - cosine);
    float squared = away * away;
    float edge = saturate(50.0 * dot(specular, float3(1.0 / 3.0)));

    return specular + (edge - specular) * (squared * squared * away);
}

public float reflectedFrom(float cosine, float index)
{
    float squared = (1.0 - cosine * cosine) / (index * index);

    if (squared >= 1.0)
    {
        return 1.0;
    }

    float beyond = sqrt(1.0 - squared);
    float across = (cosine - index * beyond) / (cosine + index * beyond);
    float along = (index * cosine - beyond) / (index * cosine + beyond);

    return (across * across + along * along) * 0.5;
}

public float indexOf(float reflected)
{
    float root = sqrt(min(reflected, MOST_REFLECTED_BY_A_SOLID));

    return (1.0 + root) / (1.0 - root);
}

float3 reflectedToward(Surface surface, float cosine)
{
    return surface.within
        ? float3(reflectedFrom(cosine, 1.0 / indexOf(surface.specular.g)))
        : surface.specular;
}

float lostAmongFacets(float alpha, float cosine)
{
    float squared = alpha * alpha;

    return lostWhereOpen(alpha, cosine / sqrt(squared + (1.0 - squared) * cosine * cosine));
}

float lostWhereOpen(float alpha, float open)
{
    static const float3 SHUT = float3(-0.01051, 0.2127, 0.1614);
    static const float3 ROUGH = float3(0.06678, 0.06765, -0.186);
    static const float2 ROUGHER = float2(-0.0913, 0.6938);
    static const float ROUGHEST = 0.03685;

    float squared = alpha * alpha;
    float3 opened = float3(1.0, open, open * open);
    float lost = dot(SHUT, opened) * (1.0 - open)
        + dot(ROUGH, opened) * alpha
        + (dot(ROUGHER, opened.xy) + ROUGHEST * alpha) * squared;
    float over = dot(float3(1.0, 0.03676, -0.792), opened)
        + dot(float2(-1.266, 1.324), opened.xy) * alpha
        + 0.542 * squared;

    return saturate(lost / over);
}

float reflectedAsAnEdge(float roughness, float cosine)
{
    float3 rougher = float3(1.0, roughness, roughness * roughness);
    float away = 1.0 - cosine;
    float reflected = dot(float3(0.9716, -1.255, 0.6043), rougher)
        + dot(float2(-1.191, 0.1101), rougher.xy) * cosine
        + 1.235 * cosine * cosine;
    float over = dot(float3(1.0, -0.1998, 6.618), rougher)
        + dot(float2(-0.7481, -11.76), rougher.xy) * cosine
        + 8.814 * cosine * cosine;

    return saturate(away * away * away * reflected / over);
}

float alphaAlongTheGrain(float alpha, float grain)
{
    return lerp(alpha, 1.0, grain * grain);
}

struct Facets
{
    float lost;
    float ofAnEdge;

    static Facets of(float alpha, float roughness, float cosine)
    {
        Facets facets;

        facets.lost = lostAmongFacets(alpha, cosine);
        facets.ofAnEdge = min(reflectedAsAnEdge(roughness, cosine), 1.0 - facets.lost);

        return facets;
    }

    static Facets along(float alphaAlong, float alpha, float runs, float cosine)
    {
        float2 squares = float2(alphaAlong * alphaAlong, alpha * alpha);
        float toward = sqrt(lerp(squares.y, squares.x, runs));
        float open = cosine
            / sqrt(toward * toward + (1.0 - toward * toward) * cosine * cosine);
        float even = sqrt(dot(squares, float2(SHARE_OF_THE_GRAIN, 1.0 - SHARE_OF_THE_GRAIN)));
        float4 drawnOut = float4(1.0, alpha, alphaAlong, alpha * alphaAlong);
        float4 seen = float4(1.0, cosine, cosine * cosine, open);
        float4 towardIt = float4(1.0, alphaAlong, toward, alphaAlong * alpha);
        float4 opened = float4(1.0, cosine, open, cosine * open);
        Facets facets;

        facets.lost = saturate(
            lostWhereOpen(even, open) + (alphaAlong - alpha) * dot(drawnOut, mul(LOST, seen)));

        float away = saturate(1.0 - cosine - dot(towardIt, mul(NEARER, opened)));
        float squared = away * away;

        facets.ofAnEdge = squared * squared * away * (1.0 - facets.lost);

        return facets;
    }
};

struct Coated
{
    float whole;
    float brightened;
    float leaves;
    float alpha;
    float3 normal;

    static Coated none()
    {
        Coated coated;

        coated.whole = 0.0;
        coated.brightened = 1.0;
        coated.leaves = 1.0;
        coated.alpha = SMOOTHEST;
        coated.normal = 0.0;

        return coated;
    }

    static Coated by(Polish polish, float3 from)
    {
        if (polish.coat <= 0.0)
        {
            return none();
        }

        Coated coated;
        float3 brightened;

        coated.normal = leaningToward(polish.coatNormal, from);
        coated.alpha = max(polish.coatRoughness * polish.coatRoughness, SMOOTHEST);

        float cosine = max(dot(coated.normal, from), 1e-3);
        float whole = wholeBy(
            Facets.of(coated.alpha, polish.coatRoughness, cosine),
            float3(REFLECTED_BY_A_COAT),
            brightened).g;

        coated.whole = whole * polish.coat;
        coated.brightened = brightened.g * polish.coat;
        coated.leaves = 1.0 - coated.whole;

        return coated;
    }
};

Facets facetsOf(Surface surface, float3 from, float cosine)
{
    float alpha = max(surface.roughness * surface.roughness, SMOOTHEST);

    if (!surface.isPolished() || surface.itsPolish().grain <= 0.0)
    {
        return Facets.of(alpha, surface.roughness, cosine);
    }

    Polish polish = surface.itsPolish();
    float runs = dot(from, polish.along);

    return Facets.along(
        alphaAlongTheGrain(alpha, polish.grain),
        alpha,
        saturate(runs * runs / max(1.0 - cosine * cosine, 1e-6)),
        cosine);
}

float3 wholeOf(Surface surface, float3 from, float cosine, out float3 brightened)
{
    return wholeBy(facetsOf(surface, from, cosine), reflectedToward(surface, cosine), brightened);
}

public float leftOfWhatItMirrors(Surface surface, Lobes lobes)
{
    float cosine = max(dot(lobes.normal, lobes.from), 1e-3);

    return 1.0 - (surface.hidesUnderASmootherCoat()
        ? lostAmongFacets(lobes.coatAlpha, max(dot(lobes.coatNormal, lobes.from), 1e-3))
        : facetsOf(surface, lobes.from, cosine).lost);
}

float3 wholeBy(Facets facets, float3 specular, out float3 brightened)
{
    float edge = saturate(50.0 * dot(specular, float3(1.0 / 3.0)));
    float lost = facets.lost;
    float once = 1.0 - lost;
    float ofAnEdge = facets.ofAnEdge;
    float3 fromAnyFacet = lerp(specular, float3(edge), MEAN_SHARE_OF_AN_EDGE);
    float leaves = sqrt(once);

    brightened = 1.0 + fromAnyFacet * (lost / leaves) / (1.0 - fromAnyFacet * (1.0 - leaves));

    return saturate((specular * (once - ofAnEdge) + edge * ofAnEdge) * brightened);
}

float4 poweredUpTo(float value)
{
    float squared = value * value;

    return float4(1.0, value, squared, squared * value);
}

public float leftBeneath(float3 sheen)
{
    return 1.0 - max(sheen.r, max(sheen.g, sheen.b));
}

Sheened sheenedBy(Surface surface, float cosine)
{
    Sheened sheened;

    sheened.gives = 0.0;
    sheened.leaves = 1.0;
    sheened.narrowed = 1.0;
    sheened.leant = 0.0;

    if (surface.sheen == 0)
    {
        return sheened;
    }

    float4 rougher = poweredUpTo(max(surface.roughnessOfTheSheen(), LEAST_ROUGHNESS_OF_A_SHEEN));
    float4 steeper = poweredUpTo(max(cosine, LEAST_COSINE_OF_A_SHEEN));

    sheened.gives = surface.colourOfTheSheen() * saturate(exp(dot(rougher, mul(GIVEN, steeper))));
    sheened.leaves = leftBeneath(sheened.gives);
    sheened.narrowed = dot(rougher, mul(NARROWED, steeper));
    sheened.leant = dot(rougher, mul(LEANT, steeper));

    return sheened;
}

public float farThrough(float far)
{
    return WENT_THROUGH - far;
}

public bool wentThrough(float far)
{
    return far <= WENT_THROUGH;
}

public bool mirrorsSharply(Surface surface)
{
    return surface.roughnessOfTheSmoothest() < SMOOTH_AS_A_MIRROR;
}

public float3 specularShareOf(Surface surface, float3 from)
{
    float3 brightened;

    if (surface.isPolished())
    {
        Lobes lobes = lobesOf(surface, from);
        float3 mirrored = (lobes.mirrorsBeneath ? lobes.whole : float3(0.0))
            + (lobes.mirrorsByItsCoat ? lobes.coatWhole : 0.0);

        return max(mirrored, 1e-3);
    }

    if (surface.waved)
    {
        return max(lobesOf(surface, from).reflected, 1e-3);
    }

    float cosine = max(dot(surface.normal, from), 1e-3);

    return surface.transmission > 0.0
        ? float3(1.0)
        : max(wholeOf(surface, from, cosine, brightened) * sheenedBy(surface, cosine).leaves, 1e-3);
}

public float3 diffuseShareOf(Surface surface, float3 from)
{
    if (surface.waved)
    {
        Lobes lobes = lobesOf(surface, from);

        return max(lobes.through + luminance(lobes.diffuse), 1e-3);
    }

    if (surface.isPolished())
    {
        Lobes lobes = lobesOf(surface, from);
        float3 seeped = surface.letsLightSeep()
            ? Seeping.of(surface.seeps).gives() * passedBeneath(surface, from)
            : float3(0.0);
        float3 dulled = (lobes.mirrorsBeneath ? float3(0.0) : lobes.whole)
            + (lobes.isCoated() && !lobes.mirrorsByItsCoat ? lobes.coatWhole : 0.0);

        return max(lobes.diffuse + seeped + lobes.sheen + dulled, 1e-3);
    }

    float cosine = max(dot(surface.normal, from), 1e-3);
    float3 brightened;
    float3 whole = wholeOf(surface, from, cosine, brightened);
    float3 scatters = surface.letsLightSeep()
        ? surface.diffuse + Seeping.of(surface.seeps).gives()
        : surface.diffuse;
    float3 diffused = scatters * (1.0 - whole) * (1.0 - surface.transmission);

    if (surface.sheen == 0)
    {
        return diffused;
    }

    Sheened sheened = sheenedBy(surface, cosine);

    return max(diffused * sheened.leaves + sheened.gives, 1e-3);
}

public float3 passedBeneath(Surface surface, float3 from)
{
    float cosine = max(dot(surface.normal, from), 1e-3);
    float3 brightened;

    float3 passed = (1.0 - wholeOf(surface, from, cosine, brightened)) * sheenedBy(surface, cosine).leaves;

    return surface.isPolished() ? passed * Coated.by(surface.itsPolish(), from).leaves : passed;
}

public Lobes lobesOf(Surface surface, float3 from)
{
    float cosine = max(dot(surface.normal, from), 1e-3);
    float3 brightened;
    float3 whole = wholeOf(surface, from, cosine, brightened);
    Lobes lobes;

    lobes.from = from;
    lobes.normal = surface.normal;
    lobes.letsThrough = surface.letsThrough;
    lobes.specular = reflectedToward(surface, cosine);
    lobes.brightened = brightened;
    lobes.diffuse = surface.diffuse * (1.0 - whole) * (1.0 - surface.transmission);
    lobes.alpha = max(surface.roughness * surface.roughness, SMOOTHEST);

    Sheened sheened = sheenedBy(surface, cosine);

    whole *= sheened.leaves;
    lobes.brightened *= sheened.leaves;
    lobes.diffuse *= sheened.leaves;
    lobes.sheen = sheened.gives;
    lobes.sheenNarrowed = sheened.narrowed;
    lobes.sheenLeant = sheened.leant;

    lobes.hasNoPolish();

    float ofTheCoat = 0.0;

    if (surface.isPolished())
    {
        Polish polish = surface.itsPolish();
        Coated coated = Coated.by(polish, from);
        bool isSharpBeneath = surface.roughness < SMOOTH_AS_A_MIRROR;
        bool isSharpAbove = polish.coat > 0.0 && polish.coatRoughness < SMOOTH_AS_A_MIRROR;

        lobes.along = polish.along;
        lobes.alphaAlong = alphaAlongTheGrain(lobes.alpha, polish.grain);
        lobes.coat = polish.coat;
        lobes.coatWhole = coated.whole;
        lobes.coatBrightened = coated.brightened;
        lobes.coatAlpha = coated.alpha;
        lobes.coatNormal = coated.normal;
        lobes.mirrorsBeneath = isSharpBeneath || !isSharpAbove;
        lobes.mirrorsByItsCoat = polish.coat > 0.0 && (isSharpAbove || !isSharpBeneath);
        ofTheCoat = coated.whole;
        whole *= coated.leaves;
        lobes.brightened *= coated.leaves;
        lobes.diffuse *= coated.leaves;
        lobes.sheen *= coated.leaves;
    }

    lobes.whole = whole;

    float once = lobes.alpha > SMOOTHEST
        ? whole.g
        : reflectedHead(lobes.specular, cosine).g * sheened.leaves;

    lobes.reflected = once;
    lobes.through = (1.0 - (surface.solid ? once : 2.0 * once / (1.0 + once))) * surface.transmission;
    lobes.oftenThrough = surface.waved && lobes.through > 0.0
        ? clamp(lobes.through, LEAST_OFTEN_EITHER_WAY, 1.0 - LEAST_OFTEN_EITHER_WAY)
        : lobes.through;

    float ofSpecular = luminance(whole);
    float ofDiffuse = luminance(lobes.diffuse);
    float together = ofSpecular + ofDiffuse;

    lobes.shareOfSpecular = together <= 0.0 || ofDiffuse <= 0.0
        ? 1.0
        : clamp(ofSpecular / together, LEAST_SHARE_OF_A_LOBE, 1.0 - LEAST_SHARE_OF_A_LOBE);

    float ofSheen = luminance(lobes.sheen);

    lobes.shareOfSheen = ofSheen > 0.0
        ? clamp(ofSheen / (ofSheen + together), LEAST_SHARE_OF_A_LOBE, 1.0 - LEAST_SHARE_OF_A_LOBE)
        : 0.0;

    if (ofTheCoat > 0.0)
    {
        lobes.shareOfTheCoat = clamp(
            ofTheCoat / (ofTheCoat + ofSheen + together),
            LEAST_SHARE_OF_A_LOBE,
            1.0 - LEAST_SHARE_OF_A_LOBE);
    }

    return lobes;
}

float spread(float alpha, float cosine)
{
    float squared = alpha * alpha;
    float part = cosine * cosine * (squared - 1.0) + 1.0;

    return squared / (PI * part * part);
}

public float passedAmongFacets(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);
    float arriving = max(dot(lobes.normal, lobes.from), 1e-4);

    return leaving > 0.0 ? 4.0 * arriving * leaving * maskedAlong(lobes, toward, arriving, leaving) : 0.0;
}

public float leavesFacetsToward(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);

    if (leaving <= 0.0)
    {
        return 0.0;
    }

    float arriving = max(dot(lobes.normal, lobes.from), 1e-4);
    float2 slants = lobes.hasAGrain()
        ? float2(length(lobes.drawnOut(lobes.from)), length(lobes.drawnOut(toward)))
        : float2(slantedBy(lobes.alpha, arriving), slantedBy(lobes.alpha, leaving));

    return leaving * (arriving + slants.x) / (leaving * slants.x + arriving * slants.y);
}

float slantedBy(float alpha, float cosine)
{
    return sqrt(alpha * alpha + (1.0 - alpha * alpha) * cosine * cosine);
}

float maskedAlong(Lobes lobes, float3 toward, float arriving, float leaving)
{
    return 0.5 / (leaving * length(lobes.drawnOut(lobes.from)) + arriving * length(lobes.drawnOut(toward)));
}

float spreadAlong(Lobes lobes, float3 between)
{
    float3 beside = cross(lobes.normal, lobes.along);
    float3 leans = float3(
        dot(between, lobes.along) / lobes.alphaAlong,
        dot(between, beside) / lobes.alpha,
        dot(between, lobes.normal));
    float part = dot(leans, leans);

    return 1.0 / (PI * lobes.alphaAlong * lobes.alpha * part * part);
}

float shadowed(float alpha, float cosine)
{
    float squared = alpha * alpha;

    return 2.0 * cosine / (cosine + sqrt(squared + (1.0 - squared) * cosine * cosine));
}

public float3 specularOf(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);
    float arriving = dot(lobes.normal, lobes.from);

    if (leaving <= 0.0 || arriving <= 0.0)
    {
        return 0.0;
    }

    float3 between = normalize(lobes.from + toward);

    if (lobes.hasAGrain())
    {
        return reflectedHead(lobes.specular, dot(between, toward)) * lobes.brightened
            * (spreadAlong(lobes, between) * maskedAlong(lobes, toward, arriving, leaving) * leaving);
    }

    float squared = lobes.alpha * lobes.alpha;
    float masked = 0.5 / (leaving * sqrt(squared + (1.0 - squared) * arriving * arriving)
        + arriving * sqrt(squared + (1.0 - squared) * leaving * leaving));

    return reflectedHead(lobes.specular, dot(between, toward)) * lobes.brightened
        * (spread(lobes.alpha, saturate(dot(lobes.normal, between))) * masked * leaving);
}

public float3 coatOf(Lobes lobes, float3 toward)
{
    return lobes.isCoated() ? specularOf(lobes.asItsCoat(), toward) : float3(0.0);
}

public float3 mirroredOf(Lobes lobes, float3 toward)
{
    float3 beneath = lobes.mirrorsBeneath ? specularOf(lobes, toward) : float3(0.0);

    return lobes.mirrorsByItsCoat ? beneath + coatOf(lobes, toward) : beneath;
}

public float3 dulledOf(Lobes lobes, float3 toward)
{
    float3 beneath = lobes.mirrorsBeneath ? float3(0.0) : specularOf(lobes, toward);

    return lobes.isCoated() && !lobes.mirrorsByItsCoat ? beneath + coatOf(lobes, toward) : beneath;
}

public float diffusedToward(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);

    return leaving * (leaving > 0.0 ? 1.0 - lobes.letsThrough : -lobes.letsThrough) / PI;
}

public float3 diffuseOf(Lobes lobes, float3 toward)
{
    return lobes.diffuse * diffusedToward(lobes, toward);
}

float densityOfTheSheen(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);
    float arriving = dot(lobes.normal, lobes.from);

    if (lobes.shareOfSheen <= 0.0 || leaving <= 0.0)
    {
        return 0.0;
    }

    float narrowed = lobes.sheenNarrowed * lobes.sheenNarrowed;
    float steep = leaving * leaving;
    float across = dot(toward, lobes.from) - leaving * arriving;
    float reached = narrowed * (1.0 - steep)
        + 2.0 * lobes.sheenNarrowed * lobes.sheenLeant * leaving * across
        + lobes.sheenLeant * lobes.sheenLeant * saturate(1.0 - arriving * arriving) * steep
        + steep;

    return narrowed * leaving / (PI * reached * reached);
}

public float3 sheenOf(Lobes lobes, float3 toward)
{
    return lobes.shareOfSheen > 0.0 ? lobes.sheen * densityOfTheSheen(lobes, toward) : float3(0.0);
}

float3 sheenedToward(Lobes lobes, float2 two)
{
    float3 first;
    float3 second;

    across(lobes.normal, first, second);

    float2 from = float2(dot(lobes.from, first), dot(lobes.from, second));
    float around = 2.0 * PI * two.x;
    float out = sqrt(two.y);
    float height = sqrt(max(1.0 - two.y, 0.0));
    float2 aside = (float2(cos(around), sin(around)) * out - from * (lobes.sheenLeant * height))
        / lobes.sheenNarrowed;

    return normalize(first * aside.x + second * aside.y + lobes.normal * height);
}

float densityOfTheDiffused(Lobes lobes, float3 toward)
{
    float diffused = diffusedToward(lobes, toward);

    if (lobes.letsThrough <= 0.0)
    {
        return diffused;
    }

    float ofItsSide = dot(lobes.normal, toward) > 0.0 ? 1.0 - lobes.letsThrough : lobes.letsThrough;

    return lerp(diffused, ofItsSide / (2.0 * PI), SHARE_A_LEAF_SENDS_EVENLY);
}

float3 diffusedBy(Lobes lobes, float picked, float2 two)
{
    bool leavesBehind = picked < lobes.letsThrough;
    float left = leavesBehind
        ? picked / lobes.letsThrough
        : (picked - lobes.letsThrough) / (1.0 - lobes.letsThrough);
    bool isSentEvenly = lobes.letsThrough > 0.0 && left < SHARE_A_LEAF_SENDS_EVENLY;
    float height = isSentEvenly ? 1.0 - two.y : sqrt(max(1.0 - two.y, 0.0));
    float out = sqrt(max(1.0 - height * height, 0.0));
    float around = 2.0 * PI * two.x;

    return turnedTo(
        leavesBehind ? -lobes.normal : lobes.normal,
        float3(out * cos(around), out * sin(around), height));
}

public float3 softOf(Lobes lobes, float3 toward)
{
    return diffuseOf(lobes, toward) + sheenOf(lobes, toward);
}

public float3 scatteredBy(Lobes lobes, float3 toward)
{
    float3 beneath = softOf(lobes, toward) + specularOf(lobes, toward);

    return lobes.isCoated() ? beneath + coatOf(lobes, toward) : beneath;
}

public float densityOf(Lobes lobes, float3 toward)
{
    float beneath = densityBeneathTheSheen(lobes, toward);
    float under = lobes.shareOfSheen > 0.0
        ? lerp(beneath, densityOfTheSheen(lobes, toward), lobes.shareOfSheen)
        : beneath;

    return lobes.shareOfTheCoat > 0.0
        ? lerp(under, densityOfTheCoat(lobes, toward), lobes.shareOfTheCoat)
        : under;
}

float densityOfTheCoat(Lobes lobes, float3 toward)
{
    return dot(lobes.coatNormal, toward) > 0.0 ? densityMirrored(lobes.asItsCoat(), toward) : 0.0;
}

public float densityMirrored(Lobes lobes, float3 toward)
{
    float arriving = max(dot(lobes.normal, lobes.from), 1e-4);
    float3 between = normalize(lobes.from + toward);

    if (lobes.hasAGrain())
    {
        return spreadAlong(lobes, between) / (2.0 * (arriving + length(lobes.drawnOut(lobes.from))));
    }

    return spread(lobes.alpha, saturate(dot(lobes.normal, between)))
        * shadowed(lobes.alpha, arriving) / (4.0 * arriving);
}

float densityBeneathTheSheen(Lobes lobes, float3 toward)
{
    float leaving = dot(lobes.normal, toward);
    float diffused = densityOfTheDiffused(lobes, toward);

    if (leaving <= 0.0)
    {
        return diffused * (1.0 - lobes.shareOfSpecular);
    }

    return lerp(diffused, densityMirrored(lobes, toward), lobes.shareOfSpecular) * (1.0 - lobes.oftenThrough);
}

float3 facet(float3 from, float2 alpha, float2 chance)
{
    float3 stretched = normalize(float3(from.xy * alpha, from.z));
    float around = 2.0 * PI * chance.x;
    float height = (1.0 - chance.y) * (1.0 + stretched.z) - stretched.z;
    float across = sqrt(saturate(1.0 - height * height));
    float3 halfway = float3(across * cos(around), across * sin(around), height) + stretched;

    return normalize(float3(halfway.xy * alpha, max(halfway.z, 1e-6)));
}

public float3 facetOf(Lobes lobes, float2 chance)
{
    float3 first;
    float3 second;

    if (lobes.hasAGrain())
    {
        first = lobes.along;
        second = cross(lobes.normal, lobes.along);
    }
    else
    {
        across(lobes.normal, first, second);
    }

    float3 from = float3(dot(lobes.from, first), dot(lobes.from, second), dot(lobes.from, lobes.normal));
    float3 between = facet(from, float2(lobes.alphaAlong, lobes.alpha), chance);

    return first * between.x + second * between.y + lobes.normal * between.z;
}

float3 throughAPane(Surface surface, Lobes lobes, float3 between)
{
    float3 mirrored = reflect(-lobes.from, between);
    float3 toward = mirrored - lobes.normal * (2.0 * dot(mirrored, lobes.normal));

    return dot(toward, surface.facing) < 0.0 ? normalize(toward) : -lobes.from;
}

float3 intoASolid(Surface surface, Lobes lobes, float3 between)
{
    float index = indexOf(surface.specular.g);
    float ratio = surface.within ? index : 1.0 / index;
    float3 tried[3] = { between, lobes.normal, surface.facing };

    for (uint one = 0; one < 3; one++)
    {
        float3 toward = refract(-lobes.from, tried[one], ratio);

        if (dot(toward, surface.facing) < 0.0)
        {
            return normalize(toward);
        }
    }

    return 0.0;
}

float spreadOf(float alpha)
{
    return alpha * 0.25 + (alpha > 0.1 ? 0.1 : 0.0);
}

public float3 passingInto(Surface surface, Lobes lobes, inout Chance chance)
{
    float3 between = lobes.alpha <= SMOOTHEST ? lobes.normal : facetOf(lobes, chance.two());

    return surface.solid ? intoASolid(surface, lobes, between) : throughAPane(surface, lobes, between);
}

public Scattered scattered(Surface surface, Lobes lobes, inout Chance chance)
{
    Scattered result;

    result.passesThrough = false;
    result.spread = lobes.alpha * 0.25 + 0.1;
    result.density = 1.0;

    if (lobes.through > 0.0 && chance.one() < lobes.oftenThrough)
    {
        bool clear = lobes.alpha <= SMOOTHEST;

        result.toward = passingInto(surface, lobes, chance);
        result.weight = any(result.toward != 0.0)
            ? surface.tintsWhatPasses() * (lobes.through / lobes.oftenThrough)
            : float3(0.0);
        result.spread = clear ? 0.0 : spreadOf(lobes.alpha);
        result.passesThrough = true;

        return result;
    }

    float picked = chance.one();
    float2 two = chance.two();
    bool coats = picked < lobes.shareOfTheCoat;

    if (lobes.shareOfTheCoat > 0.0)
    {
        picked = saturate((picked - lobes.shareOfTheCoat) / (1.0 - lobes.shareOfTheCoat));
    }

    bool sheens = !coats && picked < lobes.shareOfSheen;

    if (lobes.shareOfSheen > 0.0)
    {
        picked = saturate((picked - lobes.shareOfSheen) / (1.0 - lobes.shareOfSheen));
    }

    bool mirrors = !sheens && picked < lobes.shareOfSpecular;

    if (coats)
    {
        result.toward = reflect(-lobes.from, facetOf(lobes.asItsCoat(), two));
        result.spread = spreadOf(lobes.coatAlpha);
    }
    else if (sheens)
    {
        result.toward = sheenedToward(lobes, two);
    }
    else if (mirrors)
    {
        result.toward = reflect(-lobes.from, facetOf(lobes, two));
        result.spread = spreadOf(lobes.hasAGrain() ? sqrt(lobes.alpha * lobes.alphaAlong) : lobes.alpha);
    }
    else
    {
        result.toward = diffusedBy(
            lobes,
            (picked - lobes.shareOfSpecular) / (1.0 - lobes.shareOfSpecular),
            two);
    }

    if (surface.within)
    {
        float share = mirrors ? lobes.shareOfSpecular : 1.0 - lobes.shareOfSpecular;

        result.toward -= surface.facing * (2.0 * min(dot(result.toward, surface.facing), 0.0));
        result.weight = (mirrors ? float3(lobes.reflected) : lobes.diffuse)
            / max(share * (1.0 - lobes.oftenThrough), 1e-6);

        return result;
    }

    float density = densityOf(lobes, result.toward);

    if (density <= 0.0 || !surface.mayReach(result.toward))
    {
        result.weight = 0.0;

        return result;
    }

    result.density = density;
    result.weight = scatteredBy(lobes, result.toward) / density;

    return result;
}
