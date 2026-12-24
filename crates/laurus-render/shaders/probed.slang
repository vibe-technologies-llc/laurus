import shared.echoes;
import shared.chance;
import shared.drawing;
import shared.fog;
import shared.harmonics;
import shared.haze;
import shared.lighting;
import shared.overcast;
import shared.probes;
import shared.scattering;
import shared.shape;
import shared.shedding;
import shared.skied;
import shared.slots;
import shared.viewed;
import shared.weathering;
import shared.world;

static const uint PANES_LOOKED_THROUGH = 4;
static const uint CANDIDATES = 2;
static const float SPREAD_OF_A_RAY = 0.2;
static const float LEAST_ROUGH = 0.7;
static const float LEAST_LET_THROUGH = 0.01;

[[vk::binding(20, 0)]] StructuredBuffer<Lighting> lighting;
[[vk::binding(22, 0)]] RWStructuredBuffer<Echo> echoes;

struct Look
{
    float3 light;
    float3 sky;
    float far;
    bool isBehind;
    bool isOfTheSky;
};

float3 givenBackBy(Surface surface, float3 along, float far)
{
    Lobes lobes = lobesOf(surface, -along);
    Asked asked;

    asked.place = surface.place;
    asked.facing = surface.facing;
    asked.normal = surface.normal;
    asked.mirrored = surface.normal;
    asked.from = -along;
    asked.metresClear = far;
    asked.looksBehind = lobes.letsThrough > 0.0;
    asked.looksAhead = false;
    asked.isInTheAir = false;

    Heard heard = heardAround(asked, frame.exposure);
    float3 beyond = heard.beyond * meanGivenTheFirst(harmonics[0].rgb);
    float3 whole = lobes.diffuse
        + surface.specular * (lobes.shareOfSpecular * leftBeneath(lobes.sheen) * (1.0 - lobes.coatWhole))
        + lobes.coatWhole;

    return (heard.around + beyond) * (whole * (1.0 - lobes.letsThrough) + lobes.sheen)
        + (heard.behind + beyond) * lobes.diffuse * lobes.letsThrough;
}

float3 givenBackByTheFog(float3 from, float3 along, float far, inout Chance chance)
{
    float3 byALight = arrivingAlongTheFogByALight(from, along, far, SPREAD_OF_A_RAY, chance);
    Met met = metSomewhere(from, along, far, chance);

    if (met.share <= 0.0)
    {
        return byALight;
    }

    float3 place = from + along * met.far;
    Heard heard = heardAround(Asked.inTheAir(place, along), frame.exposure);
    float forward = met.forward();
    float3 around = heard.turnedBy(forward) + heard.beyond * skyInTheFogBy(place, along, met.colour(), forward);

    return byALight + met.share
        * (arrivingInTheFog(met, place, along, SPREAD_OF_A_RAY * met.far, CANDIDATES, chance) + around * met.colour() * met.weight);
}

Look lookedAlong(float3 from, float3 along, float width, inout Chance chance)
{
    Look look;
    float3 through = 1.0;
    float3 absorbed = 0.0;
    float crossed = 0.0;

    look.light = 0.0;
    look.sky = 0.0;
    look.far = WITHOUT_END;
    look.isBehind = false;
    look.isOfTheSky = false;

    for (uint pane = 0; pane <= PANES_LOOKED_THROUGH; pane++)
    {
        Struck hit = struck(from, along, width, chance);

        if (thereIsFog() && !any(absorbed > 0.0))
        {
            look.light += through
                * givenBackByTheFog(from, along, hit.anything ? hit.far : metresOfNothing(from, along), chance);
        }

        if (!hit.anything)
        {
            float3 sky = skyFromAt(from, along, SPREAD_OF_A_RAY);

            sky = frame.clouds.there != 0 ? skyThroughTheClouds(from, along, sky, false, 0.5) : sky;
            look.isOfTheSky = !any(absorbed > 0.0);
            look.sky = (look.isOfTheSky ? through : float3(0.0)) * sky * clearOver(from, along, metresOfNothing(from, along));

            return look;
        }

        Instance instance = instances[hit.instance];
        Material material = tinted(materials[instance.material], instance, hit.triangle, hit.between);
        Triangle triangle = triangleOf(instance, hit.triangle);
        Reached reached = reachedIn(instance, triangle, hit.between);
        Laying laying = layingAlong(instance, hit, reached, width + SPREAD_OF_A_RAY * hit.far, along);
        Bared bared;
        Surface surface = surfaceOf(instance, reached, material, laying, -along, bared);

        wearsTheWeather(surface, bared, hit.instance, SPREAD_OF_A_RAY * hit.far, -along);
        crossed += hit.far;

        if (pane == 0)
        {
            look.isBehind = dot(reached.normal, along) > 0.0;
        }

        through *= exp(-absorbed * hit.far);

        float3 clear = through * clearOver(from, along, hit.far);
        Hazed air = hazedAlong(from, along, hit.far);

        look.light += clear * air.light;
        through = clear * air.passed;

        if (instance.firstLight == NO_LIGHT)
        {
            look.light += through * surface.glow;
        }

        bool goesThrough = surface.transmission > LEAST_LET_THROUGH && pane < PANES_LOOKED_THROUGH;

        if (goesThrough)
        {
            from = surface.leftFrom(true);
            through *= surface.tintsWhatPasses() * lobesOf(surface, -along).through;
            absorbed = surface.solid && !surface.within ? surface.absorbed : float3(0.0);

            continue;
        }

        look.far = min(look.far, crossed);
        surface.roughness = max(surface.roughness, LEAST_ROUGH);
        surface.isDulledTo(LEAST_ROUGH);

        Lobes lobes = lobesOf(surface, -along);

        look.light += through
            * (arrivingByTheLightsAlone(surface, lobes, SPREAD_OF_A_RAY * hit.far, CANDIDATES, chance) + givenBackBy(surface, along, hit.far));

        return look;
    }

    return look;
}

Echo aimedFrom(float3 from, uint turn, inout Chance chance)
{
    Drawn drawn = drawnInTurn(turn, AIMED_OF_A_PROBE, Stands.at(from, float3(0.0)), chance);

    if (drawn.share <= 0.0 || drawn.lamp != NO_LIGHT)
    {
        return Echo.aimed(0.0, float3(0.0, 1.0, 0.0), false);
    }

    Offered offered = offeredByWhatWasDrawn(drawn, chance.two(), Catching.inTheAir(from, 0.0));
    float density = drawn.share * offered.densityOfASpot;

    if (density <= 0.0 || luminance(offered.light) <= 0.0)
    {
        return Echo.aimed(0.0, float3(0.0, 1.0, 0.0), false);
    }

    float3 light = offered.light * reachingTheLight(from, offered.toward, offered.far, chance) / density;

    return Echo.aimed(
        asStored(light),
        offered.toward,
        (instances[drawn.instance].slotAmongTheBoughs & SHINES_AS_A_LAMP) != 0);
}

float3 asStored(float3 light)
{
    float3 held = light / (frame.exposure * NITS_OF_A_UNIT);

    return all(isfinite(held)) ? max(held, 0.0) : float3(0.0);
}

[shader("compute")]
[numthreads(RAYS_OF_A_PROBE, 1, 1)]
void computeMain(uint3 at : SV_GroupID, uint ray : SV_GroupIndex)
{
    uint number = numberOf(at);
    uint count;
    uint stride;

    lighting.GetDimensions(count, stride);

    if (number >= count * PROBES_OF_A_BLOCK)
    {
        return;
    }

    Lighting lit = lighting[number / PROBES_OF_A_BLOCK];
    uint probe = number % PROBES_OF_A_BLOCK;
    float3 from = placeOfTheProbe(lit, probe);
    float3 along = alongTheRay(ray, turnOfTheProbe(lit, probe));
    Chance chance = Chance.of(uint2(ray, probe), lit.chance, 14);
    Look look = lookedAlong(from, along, 0.0, chance);
    uint first = number * ECHOES_OF_A_PROBE;

    echoes[first + ray] = Echo.ofARay(
        asStored(look.light),
        asStored(look.sky),
        min(look.far / lit.spacing, CELLS_REMEMBERED_AS_FAR),
        look.isBehind,
        look.isOfTheSky);

    if (ray < AIMED_OF_A_PROBE)
    {
        echoes[first + RAYS_OF_A_PROBE + ray] = frame.firstLamp > 0
            ? aimedFrom(from, ray, chance)
            : Echo.aimed(0.0, float3(0.0, 1.0, 0.0), false);
    }
}
