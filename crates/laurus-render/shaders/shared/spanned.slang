module spanned;

import shared.boxed;
import shared.looking;

static const float PIXELS_LET_PAST = 1.0;

public struct Spanned
{
    public float4 centre;
    public float4 over[3];

    public static Spanned of(Boxed boxed, float4x4 clipFromWorld)
    {
        float3x4 rows = boxed.worldFromBox;
        Spanned spanned;

        spanned.centre = mul(clipFromWorld, float4(rows[0].w, rows[1].w, rows[2].w, 1.0));

        for (uint axis = 0; axis < 3; axis++)
        {
            spanned.over[axis] = mul(
                clipFromWorld,
                float4(rows[0][axis], rows[1][axis], rows[2][axis], 0.0));
        }

        return spanned;
    }

    public float nearest()
    {
        return centre.w - abs(over[0].w) - abs(over[1].w) - abs(over[2].w);
    }

    public bool reaches(float4 plane)
    {
        float most = dot(centre, plane);

        for (uint axis = 0; axis < 3; axis++)
        {
            most += abs(dot(over[axis], plane));
        }

        return most >= 0.0;
    }

    public bool isLookedAt(Looking look)
    {
        return isInView(look.across) && reaches(float4(0.0, 0.0, 1.0, -look.depthAtItsEnd));
    }

    public bool isInView(uint2 size)
    {
        float2 wide = 1.0 + 2.0 * PIXELS_LET_PAST / float2(size);

        return reaches(float4(0.0, 0.0, -1.0, 1.0))
            && reaches(float4(1.0, 0.0, 0.0, wide.x))
            && reaches(float4(-1.0, 0.0, 0.0, wide.x))
            && reaches(float4(0.0, 1.0, 0.0, wide.y))
            && reaches(float4(0.0, -1.0, 0.0, wide.y));
    }
};
