use crate::import::*;


/// A position in a file: line and column, both from 1.
//
#[ derive( Debug, Clone, Copy, PartialEq, Eq ) ]
//
pub struct Pos
{
	/// Line, from 1.
	//
	pub line: usize,

	/// Column in characters, from 1.
	//
	pub col: usize,
}


impl Pos
{
	pub(crate) fn from_marker( m: Marker ) -> Self
	{
		Self
		{
			line: m.line()    ,
			col : m.col() + 1 ,
		}
	}
}


impl fmt::Display for Pos
{
	fn fmt( &self, f: &mut fmt::Formatter<'_> ) -> fmt::Result
	{
		write!( f, "{}:{}", self.line, self.col )
	}
}



/// Errors of cargo-yml.
//
#[ derive( Debug ) ]
//
pub enum Error
{
	/// Cargo.yml can't be converted. `file` is filled in by the caller that knows it.
	//
	Yaml
	{
		/// The Cargo.yml.
		//
		file: Option<PathBuf>,

		/// Where in the file.
		//
		pos: Pos,

		/// What is wrong.
		//
		msg: String,
	},

	/// Reading or writing a file failed.
	//
	Io
	{
		/// The file.
		//
		path: PathBuf,

		/// What went wrong.
		//
		source: io::Error,
	},

	/// Running git failed (`cargo yml check --staged`).
	//
	Git( String ),

	/// Wrong command line.
	//
	Usage( String ),
}



impl Error
{
	pub(crate) fn yaml( pos: Pos, msg: impl Into<String> ) -> Self
	{
		Self::Yaml
		{
			file: None       ,
			pos              ,
			msg : msg.into() ,
		}
	}


	pub(crate) fn io( path: impl Into<PathBuf>, source: io::Error ) -> Self
	{
		Self::Io { path: path.into(), source }
	}



	/// Name the file a [`Error::Yaml`] comes from.
	//
	pub fn in_file( self, path: &Path ) -> Self
	{
		match self
		{
			Self::Yaml { pos, msg, .. } =>
			{
				Self::Yaml
				{
					file: Some( path.to_path_buf() ) ,
					pos                              ,
					msg                              ,
				}
			}

			other => other
		}
	}
}



impl fmt::Display for Error
{
	fn fmt( &self, f: &mut fmt::Formatter<'_> ) -> fmt::Result
	{
		match self
		{
			Self::Yaml { file: Some(p), pos   , msg } => write!( f, "{}:{pos}: {msg}", p.display()    ) ,
			Self::Yaml { file: None   , pos   , msg } => write!( f, "{pos}: {msg}"                    ) ,
			Self::Io   { path         , source      } => write!( f, "{}: {source}"   , path.display() ) ,
			Self::Git  (msg)                          => write!( f, "git: {msg}"                      ) ,
			Self::Usage(msg)                          => write!( f, "{msg}"                           ) ,
		}
	}
}


impl std::error::Error for Error
{
	fn source( &self ) -> Option<&(dyn std::error::Error + 'static)>
	{
		match self
		{
			Self::Io { source, .. } => Some( source ) ,
			_                       => None           ,
		}
	}
}
