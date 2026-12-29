"""Projected-error-bounded tessellation of an isolated decorative textile fiber.
No render API dependency; errors in world units, pixels_per_unit from orthographic camera.
"""
import math

def centerline(t,length,height,turn,side):
    if not 0 <= t <= 1 or side not in (-1,1): raise ValueError('invalid parameter')
    return (side*length*t, turn*length*.42*math.sin(math.pi*t),height*math.sin(.8*math.pi*t)-.008*t)

def curvature_bound(length,height,turn):
    # Upper bound on norm of d²p/dt².
    return math.hypot(turn*length*.42*math.pi**2,height*(.8*math.pi)**2)

def tessellation(length,height,turn,pixels_per_unit,tolerance=.30):
    if not all(math.isfinite(x) for x in (length,height,turn,pixels_per_unit,tolerance)) or min(length,height,pixels_per_unit,tolerance)<=0:raise ValueError('invalid geometry or projection')
    return max(2,math.ceil(math.sqrt(curvature_bound(length,height,turn)*pixels_per_unit/(8*tolerance))))
