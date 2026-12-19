//! Find every manifest cargo will read, and regenerate or check them.
//!
//! From the crate cargo works on: the workspace root above it, the members of a workspace and every
//! `path` dependency, recursively, also outside the workspace.
//
use crate::{ import::*, generate, Error, Warning };


/// What a run found, for the caller to report.
//
#[ derive( Debug ) ]
//
pub enum Note
{
	/// Cargo.toml was (re)written.
	//
	Generated( PathBuf ),

	/// A warning from the conversion of a Cargo.yml.
	//
	Warning
	{
		/// The Cargo.yml.
		//
		file: PathBuf,

		/// The warning.
		//
		warning: Warning,
	},

	/// Cargo.toml is newer than its Cargo.yml but differs from what Cargo.yml generates: someone edited it.
	/// It's left alone. `diff` goes from what Cargo.yml generates to the Cargo.toml on disk.
	//
	HandEdited
	{
		/// The Cargo.toml.
		//
		toml: PathBuf,

		/// From what Cargo.yml generates to the file on disk.
		//
		diff: String,
	},

	/// In [`Mode::Check`]: Cargo.toml doesn't match its Cargo.yml.
	//
	Mismatch
	{
		/// The Cargo.toml.
		//
		toml: PathBuf,

		/// From what Cargo.yml generates to the Cargo.toml found. Empty when there is no Cargo.toml.
		//
		diff: String,
	},
}



/// What to do with the manifests found.
//
#[ derive( Debug, Clone, Copy, PartialEq, Eq ) ]
//
pub enum Mode
{
	/// Regenerate a Cargo.toml when its Cargo.yml is newer, warn when it was edited by hand.
	//
	Sync,

	/// Write nothing, report every Cargo.toml that doesn't match its Cargo.yml.
	//
	Check,
}


/// The directory of the manifest cargo would use: `manifest_path`'s, or the closest one at or above
/// `cwd` with a Cargo.yml or Cargo.toml.
//
pub fn crate_dir( cwd: &Path, manifest_path: Option<&Path> ) -> Option<PathBuf>
{
	if let Some( path ) = manifest_path
	{
		let path = cwd.join( path );
		return path.parent().map( Path::to_path_buf );
	}


	cwd.ancestors().find( |d| has_manifest(d) ).map( Path::to_path_buf )
}



/// Run `mode` on the crate in `dir` and every manifest cargo reads along with it.
//
pub fn run( dir: &Path, mode: Mode ) -> Result< Vec<Note>, Error >
{
	let mut walk = Walk
	{
		mode                  ,
		seen : HashSet::new() ,
		notes: Vec::new()     ,
	};

	walk.visit(dir)?;


	// Cargo looks for the workspace root in the directories above, up to the first one with a
	// `[workspace]`.
	//
	for parent in dir.ancestors().skip(1)
	{
		if !has_manifest( parent ) { continue; }

		if walk.visit( parent )?.is_some_and( |m| m.contains_key( "workspace" ) )
		{
			break;
		}
	}


	Ok( walk.notes )
}



fn has_manifest( dir: &Path ) -> bool
{
	   dir.join( "Cargo.yml" ).is_file()
	|| dir.join( "Cargo.toml" ).is_file()
}


struct Walk
{
	mode : Mode               ,
	seen : HashSet< PathBuf > ,
	notes: Vec    < Note    > ,
}



impl Walk
{
	/// Handle the manifest in `dir`, then the ones it leads to. Returns the manifest as cargo will
	/// read it, or `None` when there is none or it was already handled.
	//
	fn visit( &mut self, dir: &Path ) -> Result< Option<toml::Table>, Error >
	{
		// A path that doesn't exist is for cargo to report.
		//
		let Ok(dir) = dir.canonicalize()

		else
		{
			return Ok( None );
		};


		if !self.seen.insert( dir.clone() )
		{
			return Ok( None );
		}


		let Some( manifest ) = self.manifest( &dir )?

		else
		{
			return Ok( None );
		};


		for path in path_dependencies( &manifest )
		{
			self.visit( &dir.join(path) )?;
		}


		for member in members( &dir, &manifest )
		{
			self.visit( &member )?;
		}


		// `package.workspace` names the workspace root.
		//
		if let Some( root ) =

			manifest.get( "package" ).and_then( |p| p.get( "workspace" ) ).and_then( toml::Value::as_str )
		{
			self.visit( &dir.join(root) )?;
		}


		Ok(Some( manifest ))
	}



	/// Regenerate or check the Cargo.toml in `dir`, and return its content as cargo will read it.
	//
	fn manifest( &mut self, dir: &Path ) -> Result< Option<toml::Table>, Error >
	{
		let yml_path  = dir.join( "Cargo.yml"  );
		let toml_path = dir.join( "Cargo.toml" );


		if !yml_path.is_file()
		{
			// Not ours. Only read to find the manifests it leads to.
			//
			return Ok( fs::read_to_string(&toml_path).ok().and_then(|t| t.parse().ok()) );
		}


		let yml       = fs::read_to_string( &yml_path ).map_err( |e| Error::io( &yml_path, e ) )?;
		let generated = generate( &yml ).map_err( |e| e.in_file( &yml_path ) )?;


		for warning in generated.warnings.iter().cloned()
		{
			self.notes.push( Note::Warning { file: yml_path.clone(), warning } );
		}


		let wanted: toml::Table = generated.toml.parse().expect( "cargo-yml generates valid TOML" );

		let current = match fs::read_to_string( &toml_path )
		{
			Ok( text ) => Some( text )                            ,
			Err(e) if e.kind() == io::ErrorKind::NotFound => None ,
			Err(e) => return Err( Error::io(&toml_path, e) )      ,
		};


		let Some( current ) = current

		else
		{
			if self.mode == Mode::Sync
			{
				write( &toml_path, &generated.toml )?;

				self.notes.push( Note::Generated(toml_path) );
			}

			else
			{
				self.notes.push( Note::Mismatch { toml: toml_path, diff: String::new() } );
			}


			return Ok(Some( wanted ));
		};


		if current == generated.toml
		{
			return Ok(Some( wanted ));
		}


		// Compared as data, so a new version of cargo-yml that lays out Cargo.toml differently doesn't
		// make every Cargo.toml look edited. The new layout comes with the next change to Cargo.yml.
		//
		let current_table: Option<toml::Table> = current.parse().ok();
		let same = current_table.as_ref() == Some( &wanted );

		match self.mode
		{
			Mode::Check =>
			{
				if !same
				{
					self.notes.push( Note::Mismatch
					{
						diff: diff( &generated.toml, &current ) ,
						toml: toml_path                         ,
					});
				}


				Ok(Some( wanted ))
			}

			Mode::Sync if newer( &yml_path, &toml_path )? =>
			{
				write( &toml_path, &generated.toml )?;

				self.notes.push( Note::Generated(toml_path) );

				Ok(Some( wanted ))
			}

			Mode::Sync if same => Ok(Some( wanted )),

			Mode::Sync =>
			{
				self.notes.push( Note::HandEdited
				{
					diff: diff( &generated.toml, &current ) ,
					toml: toml_path                         ,
				});

				// Cargo reads what is on disk.
				//
				Ok( current_table )
			}
		}
	}
}



/// Whether `a` was modified after `b`.
//
fn newer( a: &Path, b: &Path ) -> Result<bool, Error>
{
	let modified = |p: &Path|
	{
		fs::metadata(p)

			.and_then( |m| m.modified() )
			.map_err( |e| Error::io( p, e ) )
	};


	Ok( modified(a)? > modified(b)? )
}


/// Write through a temporary file, so cargo never reads half a manifest.
//
fn write( path: &Path, text: &str ) -> Result<(), Error>
{
	let tmp = path.with_extension( "toml.cargo-yml" );

	fs::write( &tmp, text ).map_err( |e| Error::io( &tmp, e ) )?;

	fs::rename( &tmp, path ).map_err( |e| Error::io( path, e ) )
}


/// A unified diff from `generated` to `current`.
//
pub fn diff( generated: &str, current: &str ) -> String
{
	similar::TextDiff::from_lines( generated, current )

		.unified_diff()
		.header( "generated from Cargo.yml", "Cargo.toml" )
		.to_string()
}



/// The `path` of every dependency: in `[*dependencies]`, `[target.*.*dependencies]`,
/// `[workspace.dependencies]`, `[patch.*]` and `[replace]`.
//
fn path_dependencies( manifest: &toml::Table ) -> Vec<PathBuf>
{
	const KINDS: [&str; 5] =
	[
		"dependencies",
		"dev-dependencies",
		"dev_dependencies",
		"build-dependencies",
		"build_dependencies",
	];


	let mut tables: Vec<&toml::Value> = Vec::new();

	tables.extend( KINDS.iter().filter_map(|k| manifest.get( *k )) );


	if let Some( targets ) = manifest.get( "target" ).and_then( toml::Value::as_table )
	{
		for target in targets.values()
		{
			tables.extend( KINDS.iter().filter_map(|k| target.get( *k )) );
		}
	}


	if let Some( deps ) = manifest.get( "workspace" ).and_then( |w| w.get( "dependencies" ) )
	{
		tables.push( deps );
	}


	if let Some( patch ) = manifest.get( "patch" ).and_then( toml::Value::as_table )
	{
		tables.extend( patch.values() );
	}


	tables.extend( manifest.get("replace") );

	tables

		.iter()
		.filter_map( |t| t.as_table() )
		.flat_map( |t| t.values() )
		.filter_map( |d| d.get( "path" ).and_then( toml::Value::as_str ) )
		.map( PathBuf::from )
		.collect()
}



/// The member directories of a workspace in `dir`: `workspace.members` globs, minus `workspace.exclude`.
//
fn members( dir: &Path, manifest: &toml::Table ) -> Vec<PathBuf>
{
	let Some( workspace ) = manifest.get( "workspace" )

	else
	{
		return Vec::new();
	};


	let list = |key: &str| -> Vec<&str>
	{
		workspace

			.get              ( key                   )
			.and_then         ( toml::Value::as_array )
			.map              ( |a| a.iter().filter_map( toml::Value::as_str ).collect() )
			.unwrap_or_default()
	};


	let excluded: Vec<PathBuf> = list( "exclude" ).iter().filter_map( |e| dir.join(e).canonicalize().ok() ).collect();
	let mut found = Vec::new();


	for pattern in list( "members" )
	{
		let pattern = dir.join( pattern );


		let Ok( paths ) = glob::glob( &pattern.to_string_lossy() )

		else
		{
			continue;
		};


		for path in paths.flatten()
		{
			let Ok( path ) = path.canonicalize()

			else
			{
				continue;
			};


			if excluded.iter().any( |e| path.starts_with(e) ) { continue; }

			if has_manifest( &path ) { found.push( path ); }
		}
	}


	found
}
