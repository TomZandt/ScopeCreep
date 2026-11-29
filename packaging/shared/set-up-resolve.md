1. In Resolve, set Preferences > System > Memory and GPU > GPU Processing Mode to CUDA (Metal on a Mac). Auto or OpenCL will not do.
2. With Resolve Studio, set Preferences > System > General > External scripting using to Local, so ScopeCreep reads the Colour Setup from your project. With the free Resolve, set the Colour Setup on the ScopeCreep node's controls instead.
3. Restart Resolve. It looks for plugins only when it starts.
4. On the Color page, switch the node editor from Clip to Timeline, add a serial node as the last node and put ScopeCreep on it (Effects > OpenFX > ScopeCreep), with no grade of its own. ScopeCreep sees the picture as it is at that node, so anything done after it is not in the scopes. The last timeline node is the last step in Resolve's pipeline, which is why it is the place to put it.
5. Start ScopeCreep. It shows the picture Resolve is playing, with its scopes.
