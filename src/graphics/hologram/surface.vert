in vec3 point;
in vec3 normal;
in vec4 grid;
in vec2 part;
uniform mat3 camera;
uniform vec3 origin;
uniform vec3 projection;
out vec3 local;
out vec3 facing;
out vec4 wires;
flat out vec2 surface;
void main() {
    vec3 view = camera * (point-origin);
    gl_Position = vec4(view * projection, 1.0);
    local = point;
    facing = camera * normal;
    wires = grid;
    surface = part;
}
