use crate::ast::*;

macro_rules! impl_node {
    ($($visit:ident($Ty:ty) => $walk:ident;)*) => {
        $(
            impl Node for $Ty {
                fn id(&self) -> NodeId {
                    std::ptr::from_ref(self).addr()
                }
            }
        )*
    };
}

crate::visit::for_each_visit_hook! { impl_node! }
