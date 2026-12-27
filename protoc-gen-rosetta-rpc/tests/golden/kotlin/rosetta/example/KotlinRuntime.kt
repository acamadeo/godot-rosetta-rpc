// GENERATED CODE — do not edit. The node `RpcRuntime.gd` loads to reach every service implemented in Kotlin.
package rosetta.example

import godot.annotation.Register
import godot.annotation.Script
import rosettarpc.GodotSupport.bootstrapRpcClient
import rosettarpc.GodotSupport.dispatchBytes
import rosettarpc.GodotSupport.serviceIds
import rosettarpc.ServiceRegistry

// Godot-JVM attaches one script class per source file and finds it by looking
// for a bare `@Script`, so this class needs its own file and an imported
// annotation.
@Script
class KotlinRuntime : godot.api.Node() {
    private val registry = ServiceRegistry()

    @Register
    fun bootstrap() {
        val rpc = bootstrapRpcClient(this)
        Bootstrap.register(registry, rpc, rpcimpls.AppServiceImplementations)
    }

    @Register
    fun invoke(serviceId: String, methodId: String, requestBytes: godot.core.PackedByteArray): godot.core.PackedByteArray =
        dispatchBytes(registry, serviceId, methodId, requestBytes)

    @Register
    fun registeredServiceIds(): godot.core.PackedStringArray =
        serviceIds(registry)
}