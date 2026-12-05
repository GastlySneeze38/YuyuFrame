//! Les effets qui travaillent sur l'image entière, avant la passe de l'interface : le flou partagé
//! du verre ([`blur`]) et la clarté du fond, relue en différé ([`tone`]).

pub mod blur;
pub mod tone;
