module clusters;

public static const uint NO_CLUSTERS = 0xffffffff;
public static const uint NOTHING_COARSE = 0xffffffff;
public static const uint DRAWN_BY_THE_FIRST = 0xfffffffe;
public static const uint CLUSTERS_OF_A_PAGE = 64;

static const uint WORDS_OF_A_HEADING = 12;
static const uint WORDS_OF_A_GROUP = 5;
static const uint WORDS_OF_A_PAGE = 2;
static const uint WORDS_OF_A_CLUSTER = 7;
static const uint NO_GROUP = 0xffffffff;
static const uint BITS_OF_THE_TRIANGLES = 0xff;
static const uint LEVEL_FROM = 8;
static const float STEPS_OF_A_CORNER = 32767.0;
static const float FOR_THE_ROUNDING = 1e-3;

public bool hasClusters(uint at)
{
    return at < DRAWN_BY_THE_FIRST;
}

public struct Fineness
{
    public float3 from;
    public float aMetreAway;
    public float anywhere;

    public float allowed(float away)
    {
        return max(aMetreAway * max(away, 0.0), anywhere);
    }
};

public struct Group
{
    public float3 centre;
    public float radius;
    public float error;
};

public struct Cluster
{
    public uint goesInto;
    public uint madeBy;
    public uint firstTriangle;
    public uint triangles;
    public uint level;
    public float3 centre;
    public float3 halves;
};

public struct Stance
{
    public float3x4 rows;
    public float stretch;

    public static Stance by(float3x4 rows)
    {
        Stance stance;

        stance.rows = rows;
        stance.stretch = mostStretchedBy(rows);

        return stance;
    }

    public float metresTo(float3 centre, float3 from)
    {
        precise float3 apart = float3(
            dot(rows[0].xyz, centre) + rows[0].w,
            dot(rows[1].xyz, centre) + rows[1].w,
            dot(rows[2].xyz, centre) + rows[2].w) - from;
        precise float squared = dot(apart, apart);

        return sqrt(squared);
    }
};

float mostStretchedBy(float3x4 rows)
{
    float3x3 turned = float3x3(rows[0].xyz, rows[1].xyz, rows[2].xyz);
    float3x3 squared = mul(transpose(turned), turned);
    float most = 0.0;

    for (uint row = 0; row < 3; row++)
    {
        most = max(most, abs(squared[row].x) + abs(squared[row].y) + abs(squared[row].z));
    }

    return sqrt(most);
}

public struct Clusters
{
    public uint at;
    public uint pages;
    public uint count;
    public uint groups;
    public uint coarseFrom;
    public uint indices;
    public float3 centre;
    public float3 halves;
    public float radius;

    public static Clusters read(StructuredBuffer<uint> words, uint at)
    {
        Clusters clusters;

        clusters.at = at;
        clusters.pages = words[at];
        clusters.count = words[at + 1];
        clusters.groups = words[at + 2];
        clusters.coarseFrom = words[at + 3];
        clusters.indices = words[at + 4];
        clusters.centre = asfloat(uint3(words[at + 5], words[at + 6], words[at + 7]));
        clusters.halves = asfloat(uint3(words[at + 8], words[at + 9], words[at + 10]));
        clusters.radius = asfloat(words[at + 11]);

        return clusters;
    }

    uint clustersFrom()
    {
        return at + WORDS_OF_A_HEADING + groups * WORDS_OF_A_GROUP + pages * WORDS_OF_A_PAGE;
    }

    public Group group(StructuredBuffer<uint> words, uint number)
    {
        uint from = at + WORDS_OF_A_HEADING + number * WORDS_OF_A_GROUP;
        Group group;

        group.centre = asfloat(uint3(words[from], words[from + 1], words[from + 2]));
        group.radius = asfloat(words[from + 3]);
        group.error = asfloat(words[from + 4]);

        return group;
    }

    public uint firstTriangleOf(StructuredBuffer<uint> words, uint number)
    {
        return words[clustersFrom() + number * WORDS_OF_A_CLUSTER + 2];
    }

    public Cluster cluster(StructuredBuffer<uint> words, uint number)
    {
        uint from = clustersFrom() + number * WORDS_OF_A_CLUSTER;
        uint held = words[from + 3];
        uint3 packed = uint3(words[from + 4], words[from + 5], words[from + 6]);
        float3 least = float3(
            stepped(packed.x, 0),
            stepped(packed.x, 16),
            stepped(packed.y, 0));
        float3 most = float3(
            stepped(packed.y, 16),
            stepped(packed.z, 0),
            stepped(packed.z, 16));
        Cluster cluster;

        cluster.goesInto = words[from];
        cluster.madeBy = words[from + 1];
        cluster.firstTriangle = words[from + 2];
        cluster.triangles = held & BITS_OF_THE_TRIANGLES;
        cluster.level = held >> LEVEL_FROM;
        cluster.centre = (least + most) * 0.5;
        cluster.halves = (most - least) * 0.5;

        return cluster;
    }

    public uint clusterOf(StructuredBuffer<uint> words, uint triangle)
    {
        uint first = 0;
        uint past = count;

        while (past - first > 1)
        {
            uint middle = (first + past) / 2;

            if (firstTriangleOf(words, middle) <= triangle)
            {
                first = middle;
            }
            else
            {
                past = middle;
            }
        }

        return first;
    }

    public bool mayTakeFrom(
        StructuredBuffer<uint> words,
        uint page,
        Stance stance,
        Fineness fineness)
    {
        uint from = at + WORDS_OF_A_HEADING + groups * WORDS_OF_A_GROUP + page * WORDS_OF_A_PAGE;
        float2 errors = asfloat(uint2(words[from], words[from + 1])) * stance.stretch;
        float away = stance.metresTo(centre, fineness.from);
        float reach = radius * stance.stretch;
        float least = fineness.allowed(away - reach) * (1.0 - FOR_THE_ROUNDING);
        float most = fineness.allowed(away + reach) * (1.0 + FOR_THE_ROUNDING);

        return !(errors.x <= least) && errors.y <= most;
    }

    bool isServed(
        StructuredBuffer<uint> words,
        uint number,
        Stance stance,
        Fineness fineness)
    {
        Group group = group(words, number);
        precise float away = stance.metresTo(group.centre, fineness.from)
            - group.radius * stance.stretch;
        precise float error = group.error * stance.stretch;

        return error <= fineness.allowed(away);
    }

    public bool isInTheCut(
        StructuredBuffer<uint> words,
        Cluster cluster,
        Stance stance,
        Fineness fineness)
    {
        return (cluster.madeBy == NO_GROUP || isServed(words, cluster.madeBy, stance, fineness))
            && (cluster.goesInto == NO_GROUP || !isServed(words, cluster.goesInto, stance, fineness));
    }
};

float stepped(uint word, uint shift)
{
    return max(float(int(word << (16 - shift)) >> 16) / STEPS_OF_A_CORNER, -1.0);
}
