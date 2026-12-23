module coursing;

import shared.chance;
import shared.flights;
import shared.puffs;
import shared.shape;
import shared.wafting;

public static const uint NO_COURSE = 0xffffffff;
public static const uint AT_ITS_END = 0;
public static const uint AT_ITS_BIRTH = 1;
public static const uint ALONG_ITS_WAY = 2;

static const uint DEEPEST = 4;
static const uint MOST_KEPT = 16;
static const uint GIVEN = 11;
static const uint PAIRS_GIVEN = 6;
static const uint MOST_STOPS = 8;
static const float FARTHEST = 1e9;
static const float3 LIGHTNESS = float3(0.2126, 0.7152, 0.0722);

static const uint LIFE = 0;
static const uint SPEED = 1;
static const uint SPREAD = 2;
static const uint TOWARD = 3;
static const uint WEIGHT = 4;
static const uint SWIRLS = 5;
static const uint SPIN = 6;
static const uint SIZE = 7;
static const uint COLOUR = 8;
static const uint OPACITY = 9;
static const uint NITS = 10;

static const float LEAST_LIFE = 0.01;
static const float LONGEST_LIFE = 600.0;
static const float FASTEST = 1000.0;
static const float HEAVIEST = 100.0;
static const float LARGEST = 1000.0;
static const float BRIGHTEST = 1e9;
static const float FASTEST_SPIN = 3600.0;
static const float FALLS_A_SECOND_SQUARED = 9.81;
static const float IN_RADIANS = PI / 180.0;
static const uint STREAM_OF_THE_LANES = 17;
public static const uint STREAM_OF_THE_BIRTHS = 11;

public struct Stepping
{
    public uint doesInto;
    public uint first;
    public uint second;
    public uint third;
};

public struct Course
{
    public Emitted emitted;
    public float3 at;
    public uint parent;
    public uint firstStep;
    public uint stepsAtBirth;
    public uint steps;
    public uint firstHeld;
    public uint gives[PAIRS_GIVEN];
    public uint isARing;
    public float exposure;
    public uint when;
    public uint each;
    public float howMany;
    public float keepsSpeed;
    public float most;
    public float scale;
    public uint isHeeded;
};

[[vk::binding(27, 0)]] public StructuredBuffer<Course> courses;
[[vk::binding(28, 0)]] public StructuredBuffer<Stepping> steps;
[[vk::binding(29, 0)]] public StructuredBuffer<float4> held;

public struct Handed
{
    public float3 colour;
    public float size;
    public float opacity;
    public float nits;
    public float speed;
    public float share;
};

struct Looked
{
    float size;
    float3 colour;
    float opacity;
    float nits;
};

public struct Own
{
    public float share;
    public float age;
    public float lasts;
    public float turn;
    public float3 place;
    public uint id;
    public uint seed;
    public Handed handed;
};

public struct Kept
{
    public float3 each[MOST_KEPT];
};

public struct Drifted
{
    public Emitted emitter;
    public Born from;
    public float life;
    public float smaller;
    public float turned;
    public float spin;
    public uint id;
    public Course course;
    public Own own;
    public Kept kept;

    Looked look(float share)
    {
        Looked looked;
        Kept now = kept;
        Own then = own;

        then.share = saturate(share);
        then.age = then.share * life;
        then.lasts = life;
        runs(course, now, then, course.stepsAtBirth, course.steps);

        looked.size = clamp(given(course, now, then, SIZE).x, 0.0, LARGEST);
        looked.colour = saturate(given(course, now, then, COLOUR));
        looked.opacity = saturate(given(course, now, then, OPACITY).x);
        looked.nits = clamp(given(course, now, then, NITS).x, 0.0, BRIGHTEST);

        return looked;
    }

    Moment momentOf(float share)
    {
        Looked looked = look(share);
        Moment moment;

        moment.half = looked.size * course.scale * 0.5;
        moment.colour = looked.colour;
        moment.opacity = looked.opacity;
        moment.glow = looked.colour * (looked.nits * course.exposure);

        return moment;
    }

    public Emitted looking(float share)
    {
        Emitted looks = emitter;
        Moment moment = momentOf(share);

        looks.moments[0] = moment;
        looks.moments[1] = moment;
        looks.moments[2] = moment;

        return looks;
    }

    public Emitted solidAllAlong()
    {
        Emitted solid = emitter;

        solid.ripe = 0.5;
        solid.moments[0] = momentOf(0.0);
        solid.moments[1] = momentOf(0.5);
        solid.moments[2] = momentOf(1.0);

        return solid;
    }

    public Handed handedDown(float share, float speed)
    {
        Looked looked = look(share);
        Handed handed;

        handed.colour = looked.colour;
        handed.size = looked.size * smaller;
        handed.opacity = looked.opacity;
        handed.nits = looked.nits;
        handed.speed = speed;
        handed.share = saturate(share);

        return handed;
    }
};

float dividedBy(float one, float other)
{
    return other == 0.0 ? 0.0 : one / other;
}

float3 dividedBy(float3 one, float3 other)
{
    return float3(dividedBy(one.x, other.x), dividedBy(one.y, other.y), dividedBy(one.z, other.z));
}

float3 easedOver(float3 share)
{
    share = saturate(share);

    return share * share * (3.0 - 2.0 * share);
}

float3 ownOf(Own own, uint which)
{
    switch (which)
    {
    case 0: return own.share;
    case 1: return own.age;
    case 2: return own.lasts;
    case 3: return own.place;
    case 4: return own.turn;
    case 5: return own.handed.colour;
    case 6: return own.handed.size;
    case 7: return own.handed.opacity;
    case 8: return own.handed.nits;
    case 9: return own.handed.speed;
    default: return own.handed.share;
    }
}

float3 readOf(Course course, Kept kept, Own own, uint operand)
{
    uint which = operand & 0x3fff;

    switch (operand >> 14)
    {
    case 0: return kept.each[which % MOST_KEPT];
    case 1: return held[course.firstHeld + which].xyz;
    default: return ownOf(own, which);
    }
}

float3 given(Course course, Kept kept, Own own, uint which)
{
    return readOf(course, kept, own, (course.gives[which / 2] >> ((which & 1) * 16)) & 0xffff);
}

float3 alongStops(uint first, float at)
{
    float4 header = held[first];
    float4 from = held[first + 1];
    float3 found = from.yzw;
    uint many = min(uint(header.x), MOST_STOPS);

    for (uint stop = 1; stop < many; stop++)
    {
        float4 to = held[first + 1 + stop];
        float share = to.x > from.x
            ? saturate(dividedBy(at - from.x, to.x - from.x))
            : (at >= to.x ? 1.0 : 0.0);

        share = header.y > 0.5 ? easedOver(share).x : share;
        found = lerp(found, to.yzw, share);
        from = to;
    }

    return found;
}

float3 done(uint does, float3 a, float3 b, float3 c)
{
    switch (does)
    {
    case 0: return a + b;
    case 1: return a - b;
    case 2: return a * b;
    case 3: return dividedBy(a, b);
    case 4: return select(a > 0.0, pow(max(a, 1e-30), b), 0.0);
    case 5: return min(a, b);
    case 6: return max(a, b);
    case 7: return a - b * floor(dividedBy(a, b));
    case 8: return 1.0 - a;
    case 9: return saturate(a);
    case 10: return easedOver(a);
    case 11: return abs(a);
    case 12: return -a;
    case 13: return floor(a);
    case 14: return a - floor(a);
    case 15: return sin(a);
    case 16: return cos(a);
    case 17: return sqrt(max(a, 0.0));
    case 18: return a + (b - a) * c;
    case 20: return a.x;
    case 21: return a.y;
    case 22: return a.z;
    case 23: return dot(a, LIGHTNESS);
    case 24: return float3(a.x, b.x, c.x);
    case 25: return float3(a.xy, 0.0);
    default: return a;
    }
}

static const uint GOES_ALONG = 19;
static const uint BY_CHANCE = 26;

void runs(Course course, inout Kept kept, Own own, uint from, uint past)
{
    for (uint at = from; at < past; at++)
    {
        Stepping step = steps[course.firstStep + at];
        uint does = step.doesInto & 0xffff;
        float3 a = readOf(course, kept, own, step.first);
        float3 found;

        if (does == GOES_ALONG)
        {
            found = alongStops(course.firstHeld + (step.second & 0x3fff), a.x);
        }
        else if (does == BY_CHANCE)
        {
            Chance chance = Chance.of(uint2(own.id, own.seed), uint(a.x), STREAM_OF_THE_LANES);

            found = chance.one();
        }
        else
        {
            found = done(does, a, readOf(course, kept, own, step.second), readOf(course, kept, own, step.third));
        }

        kept.each[(step.doesInto >> 16) % MOST_KEPT] = select(isnan(found), 0.0, clamp(found, -FARTHEST, FARTHEST));
    }
}

float3 leaning(float3 toward, float3 along)
{
    float far = length(toward);

    if (far <= 1e-6 || (toward.x == 0.0 && toward.z == 0.0 && toward.y > 0.0))
    {
        return along;
    }

    float3 up = toward / far;

    return turnedTo(up, float3(along.x, -along.z, along.y));
}

float3 anywhereIn(Course course, Emitted emitter, inout Chance chance)
{
    if (course.isARing == 0)
    {
        return anywhereIn(emitter, chance);
    }

    float around = 2.0 * PI * chance.one();

    chance.two();

    return float3(cos(around), 0.0, sin(around)) * emitter.half;
}

public struct LetGoAt
{
    public float3 at;
    public float ago;
    public float3 velocity;
    public float turn;
    public float4 turned;
    public uint id;
    public Handed handed;
    public bool stands;
    public float3 facing;
};

public Drifted driftedFrom(Course course, LetGoAt begins, uint stream)
{
    Chance chance = Chance.of(uint2(begins.id, course.emitted.seed), 0, stream);
    Drifted drifted;
    Emitted emitter = course.emitted;
    Own own;

    own.share = 0.0;
    own.age = 0.0;
    own.lasts = 0.0;
    own.turn = begins.turn;
    float3 aside = anywhereIn(course, emitter, chance);

    own.place = aside / max(course.scale, 1e-6);
    own.id = begins.id;
    own.seed = emitter.seed;
    own.handed = begins.handed;

    Kept kept = {};

    runs(course, kept, own, 0, course.stepsAtBirth);

    emitter.cosineOfTheSpread = cos(clamp(given(course, kept, own, SPREAD).x, 0.0, 180.0) * IN_RADIANS);

    float3 along = leaning(given(course, kept, own, TOWARD), alongItsSpread(emitter, chance));

    if (begins.stands)
    {
        along = turnedOutward(begins.facing, along);
        aside = turnedOutward(begins.facing, aside);
        aside += begins.facing * max(-dot(aside, begins.facing), 0.0);
    }
    else
    {
        along = turnedBy(begins.turned, along);
        aside = turnedBy(begins.turned, course.at + aside);
    }

    drifted.turned = chance.one() * 2.0 * PI;

    float varies = emitter.varies;
    float life = clamp(given(course, kept, own, LIFE).x, LEAST_LIFE, LONGEST_LIFE);
    float speed = clamp(given(course, kept, own, SPEED).x, -FASTEST, FASTEST) * course.scale;
    float spin = clamp(given(course, kept, own, SPIN).x, 0.0, FASTEST_SPIN) * IN_RADIANS;

    drifted.life = life * (1.0 - varies * chance.one());
    speed *= 1.0 - varies * chance.one();
    drifted.smaller = 1.0 - varies * SMALLER_BY * chance.one();
    drifted.spin = spin * (chance.one() * 2.0 - 1.0);

    emitter.falls = float3(0.0, -FALLS_A_SECOND_SQUARED, 0.0)
        * clamp(given(course, kept, own, WEIGHT).x, -HEAVIEST, HEAVIEST);
    emitter.swirls = clamp(given(course, kept, own, SWIRLS).x * course.scale, 0.0, emitter.swirls);

    drifted.emitter = emitter;
    drifted.from.at = begins.at + aside;
    drifted.from.ago = begins.ago;
    drifted.from.along = along * speed + begins.velocity * course.keepsSpeed;
    drifted.from.turned = drifted.turned;
    drifted.from = blownFrom(emitter, drifted.from);
    drifted.id = begins.id;
    drifted.course = course;
    drifted.own = own;
    drifted.kept = kept;

    return drifted;
}

LetGoAt byItself(Course course, uint own)
{
    Emitted emitter = course.emitted;
    Passed passed = passedAt(emitter, own);
    LetGoAt begins;

    begins.at = passed.at;
    begins.ago = passed.ago;
    begins.velocity = 0.0;
    begins.turn = 0.0;
    begins.turned = passed.turned;
    begins.id = emitter.firstBirth + own;
    begins.handed = {};
    begins.stands = false;
    begins.facing = float3(0.0, 1.0, 0.0);

    return begins;
}

public uint idOf(uint parent, uint which)
{
    return mixedOnce(parent ^ mixedOnce(which + 0x9e3779b9u));
}

uint mixedOnce(uint word)
{
    word = (word ^ (word >> 16)) * 0x7feb352du;
    word = (word ^ (word >> 15)) * 0x846ca68bu;

    return word ^ (word >> 16);
}

bool letGoBy(Drifted parent, Course course, float4 turned, uint which, out LetGoAt begins)
{
    float ago = parent.from.ago;
    float agoThen;
    uint number = which;

    begins = {};

    if (course.when == ALONG_ITS_WAY)
    {
        uint last = uint(ceil(parent.life * course.howMany));
        uint latest = uint(max(floor(ago * course.howMany), 0.0));

        latest = min(latest, max(last, 1) - 1);

        if (last == 0 || latest < which)
        {
            return false;
        }

        number = which + (latest - which) / course.each * course.each;
        agoThen = ago - float(number) / course.howMany;
    }
    else
    {
        agoThen = course.when == AT_ITS_END ? ago - parent.life : ago;
    }

    if (agoThen < 0.0 || agoThen >= course.most)
    {
        return false;
    }

    begins.at = placeOf(parent.emitter, parent.from, parent.life, agoThen);
    begins.velocity = velocityOf(parent.emitter, parent.from, agoThen);
    begins.ago = agoThen;
    begins.turned = turned;
    begins.turn = course.when == ALONG_ITS_WAY
        ? saturate(float(number) / max(parent.life * course.howMany, 1.0))
        : float(which) / float(max(course.each, 1));
    begins.id = idOf(parent.id, number);
    begins.stands = false;

    if (course.isHeeded != 0)
    {
        begins.handed = parent.handedDown((ago - agoThen) / parent.life, length(begins.velocity) / max(parent.course.scale, 1e-6));
    }

    return true;
}

public bool driftedOne(uint which, uint own, out Drifted drifted)
{
    uint chain[DEEPEST];
    uint numbers[DEEPEST];
    uint links = 0;

    drifted = {};

    for (uint at = which; at != NO_COURSE && links < DEEPEST; links++)
    {
        uint each = courses[at].parent == NO_COURSE ? 0 : max(courses[at].each, 1);

        chain[links] = at;
        numbers[links] = each == 0 ? own : own % each;
        own = each == 0 ? own : own / each;
        at = courses[at].parent;
    }

    Course course = courses[chain[links - 1]];
    LetGoAt begins = byItself(course, numbers[links - 1]);

    if (begins.ago < 0.0)
    {
        return false;
    }

    drifted = driftedFrom(course, begins, STREAM_OF_THE_BIRTHS);

    for (uint link = links - 1; link > 0; link--)
    {
        course = courses[chain[link - 1]];

        LetGoAt next;

        if (!letGoBy(drifted, course, begins.turned, numbers[link - 1], next))
        {
            return false;
        }

        begins = next;
        drifted = driftedFrom(course, begins, STREAM_OF_THE_BIRTHS);
    }

    return true;
}
