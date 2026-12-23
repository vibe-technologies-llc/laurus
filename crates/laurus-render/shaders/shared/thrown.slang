module thrown;

import shared.clusters;
import shared.drawn;
import shared.looking;
import shared.world;

[[vk::binding(6, 0)]] StructuredBuffer<Looking> looking;

public static const uint SIDES_OF_A_LOOK = 4;

public struct Thrown
{
    public uint instance;
    public uint corner;
    public ByCode byCode;
    public float4 position;
    public float inside[SIDES_OF_A_LOOK];
};

public Thrown thrownOnto(uint number, uint run, uint index)
{
    uint which = instanceDrawn(whatIsDrawnBy(number));
    Looking look = looking[lookOf(number)];
    Instance instance = instances[which];
    Vertex vertex = Vertex.of(heap, instance.clusters, run, index);
    uint corner = vertex.corner;
    bool throwsNoShadow = isSeenThrough(instance);
    float3 place = placed(instance.worldFromGrid, gridPlace(instance.corners, corner));
    float4 clip = mul(look.clipFromWorld, float4(place, 1.0));
    Thrown thrown;

    thrown.instance = which;
    thrown.corner = corner;
    thrown.byCode = ByCode.at(place, vertex.firstTriangle);
    thrown.position = float4(clip.xy * look.scaled + look.shifted * clip.w, clip.zw);
    thrown.inside[0] = throwsNoShadow ? -1.0 : clip.w - clip.x;
    thrown.inside[1] = throwsNoShadow ? -1.0 : clip.w + clip.x;
    thrown.inside[2] = throwsNoShadow ? -1.0 : clip.w - clip.y;
    thrown.inside[3] = throwsNoShadow ? -1.0 : clip.w + clip.y;

    return thrown;
}
